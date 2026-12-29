//! File-name based language detection.
//!
//! Detection operates on `OsStr` bytes so that recognisable extensions still
//! work when the rest of a path is not valid Unicode.  This matters on Unix
//! systems, where file names are arbitrary byte strings.

use std::ffi::OsStr;

use crate::languages::Lang;

fn special_filename(name: &str) -> Option<Lang> {
    match name {
        "Makefile" | "GNUmakefile" | "makefile" => Some(Lang::Makefile),
        "Dockerfile" | "Containerfile" => Some(Lang::Dockerfile),
        "CMakeLists.txt" => Some(Lang::CMake),
        " meson.build" | "meson.build" => Some(Lang::Meson),
        "Justfile" | "justfile" => Some(Lang::Just),
        "Rakefile" | "Gemfile" | "Brewfile" | "Vagrantfile" => Some(Lang::Ruby),
        "Procfile" => Some(Lang::Procfile),
        ".gitignore" => Some(Lang::Gitignore),
        ".gitattributes" => Some(Lang::GitAttributes),
        ".editorconfig" => Some(Lang::EditorConfig),
        _ => None,
    }
}

fn ends_with_ignore_ascii_case(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len()
        && haystack[haystack.len() - needle.len()..].eq_ignore_ascii_case(needle)
}

fn by_extension(ext: &str) -> Option<Lang> {
    match ext {
        // C and C++
        "c" => Some(Lang::C),
        "h" => Some(Lang::CppHeader),
        "cc" | "cpp" | "cxx" | "c++" | "hh" | "hpp" | "hxx" | "h++" | "ipp" | "tpp" | "inl" => {
            Some(Lang::CPlusPlus)
        }
        // Systems and compiled languages
        "rs" => Some(Lang::Rust),
        "zig" => Some(Lang::Zig),
        "nim" => Some(Lang::Nim),
        "d" => Some(Lang::D),
        "cr" => Some(Lang::Crystal),
        "odin" => Some(Lang::Odin),
        "go" => Some(Lang::Go),
        "cob" | "cbl" => Some(Lang::COBOL),
        "asm" | "s" | "inc" => Some(Lang::Assembly),
        // JVM and .NET
        "java" => Some(Lang::Java),
        "kt" | "kts" => Some(Lang::Kotlin),
        "scala" | "sc" => Some(Lang::Scala),
        "groovy" | "gvy" => Some(Lang::Groovy),
        "gradle" => Some(Lang::Gradle),
        "cs" => Some(Lang::CSharp),
        "fs" | "fsx" => Some(Lang::FSharp),
        "vb" => Some(Lang::VisualBasic),
        // Scripting and dynamic languages
        "py" | "pyi" | "pyw" => Some(Lang::Python),
        "js" | "jsx" | "mjs" | "cjs" => Some(Lang::JavaScript),
        "ts" | "tsx" => Some(Lang::TypeScript),
        "php" => Some(Lang::PHP),
        "rb" | "rake" => Some(Lang::Ruby),
        "pl" | "pm" | "t" => Some(Lang::Perl),
        "lua" => Some(Lang::Lua),
        "r" => Some(Lang::R),
        "jl" => Some(Lang::Julia),
        "dart" => Some(Lang::Dart),
        "ex" | "exs" => Some(Lang::Elixir),
        "erl" | "hrl" => Some(Lang::Erlang),
        "clj" | "cljc" => Some(Lang::Clojure),
        "cljs" => Some(Lang::ClojureScript),
        "edn" => Some(Lang::EDN),
        "hs" | "lhs" => Some(Lang::Haskell),
        "ml" | "mli" => Some(Lang::OCaml),
        "elm" => Some(Lang::Elm),
        "purs" => Some(Lang::PureScript),
        "swift" => Some(Lang::Swift),
        "m" => Some(Lang::ObjectiveC),
        "mm" => Some(Lang::ObjectiveCPlusPlus),
        "sh" | "bash" | "zsh" => Some(Lang::Shell),
        "fish" => Some(Lang::Fish),
        "ps1" | "psm1" | "psd1" => Some(Lang::PowerShell),
        "bat" | "cmd" => Some(Lang::Batch),
        // Scientific computing
        "f" | "for" | "ftn" | "fpp" | "f77" | "f90" | "f95" | "f03" | "f08" | "f18" => {
            Some(Lang::Fortran)
        }
        // Hardware description and assembly
        "v" | "vh" => Some(Lang::Verilog),
        "sv" | "svh" => Some(Lang::SystemVerilog),
        "vhd" | "vhdl" => Some(Lang::VHDL),
        // Data, markup, styles and query languages
        "sql" => Some(Lang::SQL),
        "html" | "htm" | "xhtml" => Some(Lang::HTML),
        "xml" | "xsd" | "xsl" | "xslt" | "svg" => Some(Lang::XML),
        "css" => Some(Lang::CSS),
        "scss" => Some(Lang::SCSS),
        "sass" => Some(Lang::Sass),
        "less" => Some(Lang::Less),
        "json" => Some(Lang::JSON),
        "jsonc" => Some(Lang::JSONC),
        "yaml" | "yml" => Some(Lang::YAML),
        "toml" => Some(Lang::TOML),
        "ini" | "cfg" => Some(Lang::INI),
        "conf" => Some(Lang::Config),
        "proto" => Some(Lang::ProtocolBuffers),
        "graphql" | "gql" => Some(Lang::GraphQL),
        "md" | "markdown" => Some(Lang::Markdown),
        "rst" => Some(Lang::ReStructuredText),
        "tex" | "sty" | "cls" => Some(Lang::TeX),
        "bib" => Some(Lang::BibTeX),
        // Build and configuration
        "cmake" => Some(Lang::CMake),
        "mk" | "mak" | "make" => Some(Lang::Makefile),
        "nix" => Some(Lang::Nix),
        "bzl" | "bazel" => Some(Lang::Starlark),
        "tf" => Some(Lang::Terraform),
        "hcl" => Some(Lang::HCL),
        "dockerfile" => Some(Lang::Dockerfile),
        "wat" | "wast" => Some(Lang::WebAssemblyText),
        _ => None,
    }
}

/// Identify the language of a file from its final path component.
///
/// The special-name table is case-sensitive, extension matching is
/// case-insensitive, and compound suffixes such as `.gradle.kts` take
/// precedence over their final component.  These rules mirror `loc.py`.
pub fn identify(name: &OsStr) -> Option<Lang> {
    if let Some(text) = name.to_str() {
        if let Some(lang) = special_filename(text) {
            return Some(lang);
        }
    }

    let bytes = name.as_encoded_bytes();
    if ends_with_ignore_ascii_case(bytes, b".gradle.kts") {
        return Some(Lang::GradleKotlin);
    }

    let dot = bytes.iter().rposition(|&b| b == b'.')?;
    let ext_bytes = &bytes[dot + 1..];
    if ext_bytes.is_empty() || !ext_bytes.is_ascii() {
        return None;
    }
    let ext = std::str::from_utf8(ext_bytes).ok()?;

    if let Some(lang) = by_extension(ext) {
        return Some(lang);
    }
    if ext.bytes().any(|b| b.is_ascii_uppercase()) {
        return by_extension(&ext.to_ascii_lowercase());
    }
    None
}

/// True when `name` is one of the well-known names that are counted even
/// though they start with a dot.
pub fn is_special_filename(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|text| special_filename(text).is_some())
}

/// The extension candidate used by `--include`, lower-cased without its dot.
///
/// This follows `pathlib.Path.suffix`: a leading dot does not create a suffix,
/// and a trailing dot yields no usable candidate.  The returned value is
/// `None` when there is no candidate, so an empty include token can never
/// match it.
pub fn include_extension(name: &OsStr) -> Option<String> {
    let bytes = name.as_encoded_bytes();
    let dot = bytes.iter().rposition(|&b| b == b'.')?;
    if dot == 0 || dot + 1 == bytes.len() {
        return None;
    }
    let ext_bytes = &bytes[dot + 1..];
    let ext = std::str::from_utf8(ext_bytes).ok()?;
    Some(ext.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_special_names_case_sensitively() {
        assert_eq!(identify(OsStr::new("Makefile")), Some(Lang::Makefile));
        assert_eq!(identify(OsStr::new("makefile")), Some(Lang::Makefile));
        assert_eq!(identify(OsStr::new("MAKEFILE")), None);
        assert_eq!(identify(OsStr::new(".gitignore")), Some(Lang::Gitignore));
        assert_eq!(identify(OsStr::new(".GITIGNORE")), None);
        assert!(is_special_filename(OsStr::new(".gitattributes")));
        assert!(is_special_filename(OsStr::new(" meson.build")));
    }

    #[test]
    fn recognizes_all_well_known_names() {
        let names = [
            ("Makefile", Lang::Makefile),
            ("GNUmakefile", Lang::Makefile),
            ("makefile", Lang::Makefile),
            ("Dockerfile", Lang::Dockerfile),
            ("Containerfile", Lang::Dockerfile),
            ("CMakeLists.txt", Lang::CMake),
            ("meson.build", Lang::Meson),
            (" meson.build", Lang::Meson),
            ("Justfile", Lang::Just),
            ("justfile", Lang::Just),
            ("Rakefile", Lang::Ruby),
            ("Gemfile", Lang::Ruby),
            ("Brewfile", Lang::Ruby),
            ("Vagrantfile", Lang::Ruby),
            ("Procfile", Lang::Procfile),
            (".gitignore", Lang::Gitignore),
            (".gitattributes", Lang::GitAttributes),
            (".editorconfig", Lang::EditorConfig),
        ];
        for (name, language) in names {
            assert_eq!(identify(OsStr::new(name)), Some(language), "{name}");
        }
    }

    #[test]
    fn recognizes_compound_and_ambiguous_extensions() {
        assert_eq!(
            identify(OsStr::new("settings.gradle.kts")),
            Some(Lang::GradleKotlin)
        );
        assert_eq!(
            identify(OsStr::new("SETTINGS.GRADLE.KTS")),
            Some(Lang::GradleKotlin)
        );
        assert_eq!(identify(OsStr::new("gradle.kts")), Some(Lang::Kotlin));
        assert_eq!(identify(OsStr::new("header.h")), Some(Lang::CppHeader));
        assert_eq!(identify(OsStr::new("main.C")), Some(Lang::C));
        assert_eq!(identify(OsStr::new("main.c++")), Some(Lang::CPlusPlus));
        assert_eq!(identify(OsStr::new(".rs")), Some(Lang::Rust));
    }

    #[test]
    fn include_extension_matches_pathlib_rules() {
        assert_eq!(
            include_extension(OsStr::new("main.RS")),
            Some("rs".to_string())
        );
        assert_eq!(include_extension(OsStr::new(".rs")), None);
        assert_eq!(include_extension(OsStr::new("foo.")), None);
        assert_eq!(
            include_extension(OsStr::new("..rs")),
            Some("rs".to_string())
        );
        assert_eq!(
            include_extension(OsStr::new("archive.tar.gz")),
            Some("gz".to_string())
        );
    }

    #[test]
    fn works_with_non_utf8_prefixes() {
        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt;
            let name = OsString::from_vec(vec![0xff, b'.', b'r', b's']);
            assert_eq!(identify(&name), Some(Lang::Rust));
        }
    }
}
