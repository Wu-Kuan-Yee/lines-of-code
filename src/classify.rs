//! Byte-level line classification.
//!
//! The parser is deliberately practical rather than language-complete: it
//! tracks string literals and comments well enough to classify physical lines,
//! carries block-comment and multi-line-string state across line boundaries,
//! and never needs to decode the whole file into a `String`.
//!
//! Line boundaries follow Python's `str.splitlines`: `\n`, `\r`, `\r\n`, vertical
//! tab, form feed, the four C0 information separators, NEL, U+2028 and U+2029
//! all start a new physical line.  A UTF-8 byte-order mark at the beginning of
//! the file is ignored.

use crate::languages::Syntax;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LineCounts {
    pub code: u64,
    pub comments: u64,
    pub blank: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QuoteState {
    Single,
    Triple,
}

#[inline]
fn record(counts: &mut LineCounts, has_code: bool, has_comment: bool) {
    if has_code {
        counts.code += 1;
    } else if has_comment {
        counts.comments += 1;
    } else {
        counts.blank += 1;
    }
}

#[inline]
fn starts_with_at(data: &[u8], at: usize, needle: &[u8]) -> bool {
    data.len().saturating_sub(at) >= needle.len() && &data[at..at + needle.len()] == needle
}

/// Length of a line separator at `at`, or `None` if this is ordinary content.
#[inline]
fn line_separator_len(data: &[u8], at: usize) -> Option<usize> {
    let rest = &data[at..];
    let first = rest[0];
    match first {
        b'\n' | 0x0B | 0x0C | 0x1C | 0x1D | 0x1E => Some(1),
        b'\r' => {
            if rest.get(1) == Some(&b'\n') {
                Some(2)
            } else {
                Some(1)
            }
        }
        0xC2 if rest.get(1) == Some(&0x85) => Some(2),
        0xE2 if rest.get(1) == Some(&0x80) && matches!(rest.get(2), Some(0xA8 | 0xA9)) => Some(3),
        _ => None,
    }
}

fn find_line_end(data: &[u8], mut at: usize) -> usize {
    while at < data.len() {
        if line_separator_len(data, at).is_some() {
            break;
        }
        at += 1;
    }
    at
}

#[inline]
fn is_inline_ascii_space(byte: u8) -> bool {
    byte == b' ' || byte == b'\t' || byte == 0x1F
}

/// `str.isspace()` for the non-ASCII code points that can appear inside a
/// physical line.  Line separators are handled before this function is called.
#[inline]
fn is_unicode_space(codepoint: u32) -> bool {
    matches!(
        codepoint,
        0x09..=0x0D
            | 0x1C..=0x1F
            | 0x20
            | 0x85
            | 0xA0
            | 0x1680
            | 0x2000..=0x200A
            | 0x2028
            | 0x2029
            | 0x202F
            | 0x205F
            | 0x3000
    )
}

/// Decode one valid UTF-8 scalar value starting at `at`.
#[inline]
fn decode_utf8(data: &[u8], at: usize) -> Option<(u32, usize)> {
    let first = *data.get(at)?;
    let (len, min) = match first {
        0xC2..=0xDF => (2, 0x80),
        0xE0..=0xEF => (3, 0x800),
        0xF0..=0xF4 => (4, 0x1_0000),
        _ => return None,
    };
    let end = at.checked_add(len)?;
    if end > data.len() {
        return None;
    }
    let text = std::str::from_utf8(&data[at..end]).ok()?;
    let ch = text.chars().next()?;
    debug_assert!((ch as u32) >= min);
    Some((ch as u32, len))
}

/// Classify physical lines in `data` according to `syntax`.
///
/// A line containing both source and a comment is source.  Empty input
/// produces no lines; a trailing line separator does not create an additional
/// empty line.
pub fn classify(data: &[u8], syntax: &Syntax) -> LineCounts {
    let mut counts = LineCounts::default();
    let mut at = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let end = data.len();
    let mut line_start = at;
    let mut line_number = 0u64;
    let mut has_code = false;
    let mut has_comment = false;

    let mut block_close: Option<&'static [u8]> = None;
    let mut block_depth: u32 = 0;
    let mut quote: Option<u8> = None;
    let mut quote_state = QuoteState::Single;
    let mut escaped = false;

    // Bytes that can begin a quote, a line marker or a block opener.  Most
    // source bytes are not in this set, so the common path avoids repeated
    // token comparisons while scanning ordinary code.
    let mut literal_leads: u128 = 0;
    for &byte in syntax.quote_chars {
        if byte < 0x80 {
            literal_leads |= 1u128 << byte;
        }
    }
    for &marker in syntax.line {
        if let Some(&first) = marker.as_bytes().first() {
            if first < 0x80 {
                literal_leads |= 1u128 << first;
            }
        }
    }
    for &(open, _) in syntax.block {
        if let Some(&first) = open.as_bytes().first() {
            if first < 0x80 {
                literal_leads |= 1u128 << first;
            }
        }
    }

    // Inside an active block only the close marker and, for nested syntaxes,
    // the openers need to be recognized.
    let mut block_leads: u128 = 0;
    for &(open, close) in syntax.block {
        if let Some(&first) = open.as_bytes().first() {
            if first < 0x80 {
                block_leads |= 1u128 << first;
            }
        }
        if let Some(&first) = close.as_bytes().first() {
            if first < 0x80 {
                block_leads |= 1u128 << first;
            }
        }
    }

    while at < end {
        let first = data[at];
        if first <= 0x1E || first == 0xC2 || first == 0xE2 {
            if let Some(separator_len) = line_separator_len(data, at) {
                record(&mut counts, has_code, has_comment);
                has_code = false;
                has_comment = false;
                at += separator_len;
                line_start = at;
                line_number += 1;
                continue;
            }
        }

        if line_number == 0
            && at == line_start
            && syntax.hashbang
            && starts_with_at(data, at, b"#!")
        {
            has_comment = true;
            at = find_line_end(data, at);
            continue;
        }

        if let Some(close) = block_close {
            has_comment = true;

            if first < 0x80 && (block_leads & (1u128 << first)) == 0 {
                at += 1;
                continue;
            }

            if syntax.nested {
                let mut opened = false;
                for &(open, _) in syntax.block {
                    if starts_with_at(data, at, open.as_bytes()) {
                        block_depth = block_depth.saturating_add(1);
                        at += open.len();
                        opened = true;
                        break;
                    }
                }
                if opened {
                    continue;
                }
            }

            if starts_with_at(data, at, close) {
                block_depth = block_depth.saturating_sub(1);
                at += close.len();
                if block_depth == 0 {
                    block_close = None;
                }
                continue;
            }

            // A block comment has no string semantics; advance by one byte.
            at += 1;
            continue;
        }

        if let Some(active_quote) = quote {
            has_code = true;

            if quote_state == QuoteState::Triple {
                if first != active_quote {
                    at += 1;
                    continue;
                }
                if !escaped && starts_with_at(data, at, &[active_quote; 3]) {
                    quote = None;
                    at += 3;
                    continue;
                }
                at += 1;
                continue;
            }

            if first == active_quote && !escaped {
                quote = None;
            }
            escaped = first == b'\\' && !escaped;
            at += 1;
            continue;
        }

        let byte = first;

        if byte < 0x80 && (literal_leads & (1u128 << byte)) != 0 {
            if syntax.quote_chars.contains(&byte) {
                has_code = true;
                if syntax.triple_quotes && starts_with_at(data, at, &[byte; 3]) {
                    quote = Some(byte);
                    quote_state = QuoteState::Triple;
                    at += 3;
                } else {
                    quote = Some(byte);
                    quote_state = QuoteState::Single;
                    escaped = false;
                    at += 1;
                }
                continue;
            }

            let mut matched_line_marker = false;
            for &marker in syntax.line {
                if starts_with_at(data, at, marker.as_bytes()) {
                    matched_line_marker = true;
                    break;
                }
            }
            if matched_line_marker {
                has_comment = true;
                at = find_line_end(data, at);
                continue;
            }

            let mut opened_block = None;
            for &(open, close) in syntax.block {
                if starts_with_at(data, at, open.as_bytes()) {
                    opened_block = Some((open.len(), close.as_bytes()));
                    break;
                }
            }
            if let Some((open_len, close)) = opened_block {
                has_comment = true;
                block_close = Some(close);
                block_depth = 1;
                at += open_len;
                continue;
            }

            if !is_inline_ascii_space(byte) {
                has_code = true;
            }
            at += 1;
            continue;
        }

        if byte < 0x80 {
            if !is_inline_ascii_space(byte) {
                has_code = true;
            }
            at += 1;
            continue;
        }

        // Only a small set of leading bytes can begin non-ASCII whitespace.
        if matches!(byte, 0xC2 | 0xE1 | 0xE2 | 0xE3) {
            if let Some((codepoint, len)) = decode_utf8(data, at) {
                if !is_unicode_space(codepoint) {
                    has_code = true;
                }
                at += len;
                continue;
            }
        }

        // Invalid UTF-8 is treated like U+FFFD by the reference decoder:
        // never whitespace, never a comment marker.
        has_code = true;
        at += 1;
    }

    if at > line_start {
        record(&mut counts, has_code, has_comment);
    }

    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::languages::{Lang, NO_SYNTAX};

    fn count(language: Lang, source: &str) -> LineCounts {
        classify(source.as_bytes(), language.syntax())
    }

    #[test]
    fn counts_plain_lines() {
        assert_eq!(
            count(Lang::C, "int x;\n\n  \n// note\n"),
            LineCounts {
                code: 1,
                comments: 1,
                blank: 2
            }
        );
    }

    #[test]
    fn code_wins_over_comments() {
        assert_eq!(
            count(Lang::C, "int x; // note\n"),
            LineCounts {
                code: 1,
                ..LineCounts::default()
            }
        );
    }

    #[test]
    fn tracks_block_comments_and_strings() {
        let source = "\
int a = 1; /* start
   still comment
*/
char *s = \"/* not a comment */\";
/* one */ int b = 2;
";
        assert_eq!(
            count(Lang::C, source),
            LineCounts {
                code: 3,
                comments: 2,
                blank: 0
            }
        );
    }

    #[test]
    fn empty_lines_inside_comments_are_blank() {
        let source = "/*\n\n   \n*/\n";
        assert_eq!(
            count(Lang::C, source),
            LineCounts {
                code: 0,
                comments: 3,
                blank: 1
            }
        );
    }

    #[test]
    fn supports_hashbang_and_triple_quotes() {
        let source = "#!/usr/bin/env python3\nprint(\"#\")\n\"\"\"doc\n\nmore\n\"\"\"\n";
        assert_eq!(
            count(Lang::Python, source),
            LineCounts {
                code: 4,
                comments: 1,
                blank: 1
            }
        );
    }

    #[test]
    fn nested_block_comments_are_optional() {
        let rust = "/* outer /* inner */ still outer */\n";
        assert_eq!(
            count(Lang::Rust, rust),
            LineCounts {
                code: 0,
                comments: 1,
                blank: 0
            }
        );
        let c = "/* outer /* inner */ still outer */\n";
        assert_eq!(
            count(Lang::C, c),
            LineCounts {
                code: 1,
                comments: 0,
                blank: 0
            }
        );
    }

    #[test]
    fn line_markers_shadow_block_markers() {
        // Lua's line marker matches before its block marker in the reference
        // implementation, so a "--[[" line is comment-only and does not open
        // block state.
        let source = "--[[\nstill code\n]]\n";
        assert_eq!(
            count(Lang::Lua, source),
            LineCounts {
                code: 2,
                comments: 1,
                blank: 0
            }
        );
    }

    #[test]
    fn follows_python_line_separators() {
        let source = "a\r\n\r\nb\u{2028}c\u{2029}\u{85}d\u{000B} e\u{000C}\u{001C}\u{001D}\u{001E}";
        assert_eq!(
            count(NO_SYNTAX_LANG, source),
            LineCounts {
                code: 5,
                comments: 0,
                blank: 5
            }
        );
    }

    const NO_SYNTAX_LANG: Lang = Lang::JSON;

    #[test]
    fn strips_a_leading_bom() {
        let source = b"\xEF\xBB\xBFint x;\n";
        assert_eq!(
            classify(source, Lang::C.syntax()),
            LineCounts {
                code: 1,
                comments: 0,
                blank: 0
            }
        );
        assert_eq!(
            classify(b"\xEF\xBB\xBF", Lang::C.syntax()),
            LineCounts::default()
        );
    }

    #[test]
    fn unicode_whitespace_is_blank_but_invalid_utf8_is_code() {
        let mut source = "\u{00A0}\u{3000}\n".as_bytes().to_vec();
        source.extend_from_slice(b"\xFF\n");
        assert_eq!(
            classify(&source, Lang::C.syntax()),
            LineCounts {
                code: 1,
                comments: 0,
                blank: 1
            }
        );
    }

    #[test]
    fn no_syntax_counts_non_blank_as_code() {
        let source = "// not special\n\nvalue\n";
        assert_eq!(
            classify(source.as_bytes(), &NO_SYNTAX),
            LineCounts {
                code: 2,
                comments: 0,
                blank: 1
            }
        );
    }

    #[test]
    fn multiline_strings_survive_blank_lines() {
        let source = "x = \"\"\"one\n\ntwo\"\"\"\n";
        assert_eq!(
            count(Lang::Python, source),
            LineCounts {
                code: 2,
                comments: 0,
                blank: 1
            }
        );
    }
}
