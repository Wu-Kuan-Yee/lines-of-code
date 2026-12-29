//! Text, JSON and CSV report rendering.

use std::fmt::Write as _;
use std::path::Path;

use crate::cli::VERSION;
use crate::languages::Lang;
use crate::paths::display_path;
use crate::scan::{Counts, Report};

const REPORT_WIDTH: usize = 78;

fn thousand_separated(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    let first = digits.len() % 3;
    if first > 0 {
        out.push_str(&digits[..first]);
        if digits.len() > first {
            out.push(',');
        }
    }
    for (index, chunk) in digits.as_bytes()[first..].chunks(3).enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str(std::str::from_utf8(chunk).expect("digits are ASCII"));
    }
    out
}

fn languages_by_size(report: &Report) -> Vec<(Lang, Counts)> {
    let mut languages: Vec<_> = report.language_totals().collect();
    languages.sort_by(|left, right| {
        right
            .1
            .code
            .cmp(&left.1.code)
            .then_with(|| right.1.files.cmp(&left.1.files))
            .then_with(|| left.0.name().cmp(right.0.name()))
    });
    languages
}

fn languages_by_name(report: &Report) -> Vec<(Lang, Counts)> {
    let mut languages: Vec<_> = report.language_totals().collect();
    languages.sort_by(|left, right| {
        let left_key = left.0.name().to_ascii_lowercase();
        let right_key = right.0.name().to_ascii_lowercase();
        left_key
            .cmp(&right_key)
            .then_with(|| left.0.name().cmp(right.0.name()))
    });
    languages
}

pub fn render_text(root: &Path, report: &Report, show_errors: bool) -> String {
    let grand = report.aggregate();
    let mut out = String::new();

    out.push('\n');
    writeln!(out, "{}", "=".repeat(REPORT_WIDTH)).unwrap();
    writeln!(out, " Project : {}", display_path(root)).unwrap();
    writeln!(out, " LOC     : {VERSION}").unwrap();
    writeln!(out, "{}", "=".repeat(REPORT_WIDTH)).unwrap();
    writeln!(
        out,
        "{:<23}{:>9}{:>14}{:>14}{:>12}",
        "Language", "Files", "Code", "Comments", "Blank"
    )
    .unwrap();
    writeln!(out, "{}", "-".repeat(REPORT_WIDTH)).unwrap();

    for (language, counts) in languages_by_size(report) {
        writeln!(
            out,
            "{:<23}{:>9}{:>14}{:>14}{:>12}",
            language.name(),
            thousand_separated(counts.files),
            thousand_separated(counts.code),
            thousand_separated(counts.comments),
            thousand_separated(counts.blank)
        )
        .unwrap();
    }

    writeln!(out, "{}", "-".repeat(REPORT_WIDTH)).unwrap();
    writeln!(
        out,
        "{:<23}{:>9}{:>14}{:>14}{:>12}",
        "TOTAL",
        thousand_separated(grand.files),
        thousand_separated(grand.code),
        thousand_separated(grand.comments),
        thousand_separated(grand.blank)
    )
    .unwrap();
    writeln!(out, "{}", "=".repeat(REPORT_WIDTH)).unwrap();

    let physical = grand.code + grand.comments + grand.blank;
    writeln!(
        out,
        "Source code lines : {}",
        thousand_separated(grand.code)
    )
    .unwrap();
    writeln!(
        out,
        "Comment-only lines: {}",
        thousand_separated(grand.comments)
    )
    .unwrap();
    writeln!(
        out,
        "Blank lines       : {}",
        thousand_separated(grand.blank)
    )
    .unwrap();
    writeln!(out, "Physical lines    : {}", thousand_separated(physical)).unwrap();
    writeln!(
        out,
        "Skipped files     : {}",
        thousand_separated(report.skipped)
    )
    .unwrap();

    if !report.errors.is_empty() {
        writeln!(
            out,
            "Read errors       : {}",
            thousand_separated(report.errors.len() as u64)
        )
        .unwrap();
        if show_errors {
            for error in &report.errors {
                writeln!(out, "  ! {}: {}", display_path(&error.path), error.message).unwrap();
            }
        }
    }
    out.push('\n');
    out
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                write!(out, "\\u{:04x}", ch as u32).unwrap();
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

fn push_json_counts(out: &mut String, indent: &str, counts: Counts) {
    writeln!(out, "{indent}\"files\": {},", counts.files).unwrap();
    writeln!(out, "{indent}\"code\": {},", counts.code).unwrap();
    writeln!(out, "{indent}\"comments\": {},", counts.comments).unwrap();
    writeln!(out, "{indent}\"blank\": {}", counts.blank).unwrap();
}

pub fn render_json(root: &Path, report: &Report) -> String {
    let grand = report.aggregate();
    let languages = languages_by_name(report);
    let mut out = String::new();

    out.push_str("{\n");
    out.push_str("  \"tool\": \"loc\",\n");
    out.push_str("  \"version\": ");
    push_json_string(&mut out, VERSION);
    out.push_str(",\n");
    out.push_str("  \"root\": ");
    push_json_string(&mut out, &display_path(root));
    out.push_str(",\n");
    out.push_str("  \"summary\": {\n");
    push_json_counts(&mut out, "    ", grand);
    out.push_str("  },\n");

    if languages.is_empty() {
        out.push_str("  \"languages\": {},\n");
    } else {
        out.push_str("  \"languages\": {\n");
        for (index, (language, counts)) in languages.iter().enumerate() {
            out.push_str("    ");
            push_json_string(&mut out, language.name());
            out.push_str(": {\n");
            push_json_counts(&mut out, "      ", *counts);
            out.push_str("    }");
            if index + 1 < languages.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("  },\n");
    }

    writeln!(out, "  \"skipped_files\": {},", report.skipped).unwrap();
    if report.errors.is_empty() {
        out.push_str("  \"read_errors\": []\n");
    } else {
        out.push_str("  \"read_errors\": [\n");
        for (index, error) in report.errors.iter().enumerate() {
            out.push_str("    {\n");
            out.push_str("      \"file\": ");
            push_json_string(&mut out, &display_path(&error.path));
            out.push_str(",\n");
            out.push_str("      \"error\": ");
            push_json_string(&mut out, &error.message);
            out.push_str("\n    }");
            if index + 1 < report.errors.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("  ]\n");
    }
    out.push_str("}\n");
    out
}

fn push_csv_field(out: &mut String, field: &str) {
    let needs_quotes = field
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\n' | b'\r'));
    if !needs_quotes {
        out.push_str(field);
        return;
    }
    out.push('"');
    for ch in field.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
}

fn push_csv_row(out: &mut String, fields: &[String]) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_csv_field(out, field);
    }
    out.push_str("\r\n");
}

pub fn render_csv(report: &Report) -> String {
    let grand = report.aggregate();
    let mut out = String::new();

    push_csv_row(
        &mut out,
        &[
            "Language".to_string(),
            "Files".to_string(),
            "Code".to_string(),
            "Comments".to_string(),
            "Blank".to_string(),
        ],
    );

    for (language, counts) in languages_by_name(report) {
        push_csv_row(
            &mut out,
            &[
                language.name().to_string(),
                counts.files.to_string(),
                counts.code.to_string(),
                counts.comments.to_string(),
                counts.blank.to_string(),
            ],
        );
    }

    push_csv_row(
        &mut out,
        &[
            "TOTAL".to_string(),
            grand.files.to_string(),
            grand.code.to_string(),
            grand.comments.to_string(),
            grand.blank.to_string(),
        ],
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_thousands() {
        assert_eq!(thousand_separated(0), "0");
        assert_eq!(thousand_separated(999), "999");
        assert_eq!(thousand_separated(1_000), "1,000");
        assert_eq!(thousand_separated(1_234_567), "1,234,567");
    }

    #[test]
    fn escapes_json_strings() {
        let mut out = String::new();
        push_json_string(&mut out, "a\"b\\c\n\u{0001}é");
        assert_eq!(out, "\"a\\\"b\\\\c\\n\\u0001é\"");
    }

    #[test]
    fn quotes_csv_fields_only_when_needed() {
        let mut out = String::new();
        push_csv_field(&mut out, "plain");
        push_csv_field(&mut out, "a,b");
        push_csv_field(&mut out, "a\"b");
        assert_eq!(out, "plain\"a,b\"\"a\"\"b\"");
    }
}
