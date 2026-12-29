//! Language metadata: names, comment syntax and quote rules.
//!
//! The tables intentionally preserve the behaviour of `loc.py` 2.0.0.  A few
//! languages have no comment syntax in that reference implementation and are
//! therefore treated as whole-line source; that is represented by
//! [`NO_SYNTAX`].

/// A line/block comment grammar for one language.
///
/// All markers are ASCII.  `line` markers are tested before block markers,
/// exactly as in the reference implementation.  When two markers can match at
/// the same position, the first entry in the slice wins.
#[derive(Clone, Copy, Debug)]
pub struct Syntax {
    pub line: &'static [&'static str],
    pub block: &'static [(&'static str, &'static str)],
    pub nested: bool,
    pub hashbang: bool,
    pub quote_chars: &'static [u8],
    pub triple_quotes: bool,
}

const QUOTES: &[u8] = b"'\"";
const NO_QUOTES: &[u8] = b"";

pub const NO_SYNTAX: Syntax = Syntax {
    line: &[],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const C_STYLE: Syntax = Syntax {
    line: &["//"],
    block: &[("/*", "*/")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const C_NESTED: Syntax = Syntax {
    nested: true,
    ..C_STYLE
};

const SHELL: Syntax = Syntax {
    line: &["#"],
    block: &[],
    nested: false,
    hashbang: true,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const HASH: Syntax = Syntax {
    line: &["#"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const PYTHON: Syntax = Syntax {
    line: &["#"],
    block: &[],
    nested: false,
    hashbang: true,
    quote_chars: QUOTES,
    triple_quotes: true,
};

const LUA: Syntax = Syntax {
    line: &["--"],
    block: &[("--[[", "]]")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const EDN: Syntax = Syntax {
    line: &[";"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const SQL: Syntax = Syntax {
    line: &["--"],
    block: &[("/*", "*/")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const MARKUP_COMMENT: Syntax = Syntax {
    line: &[],
    block: &[("<!--", "-->")],
    nested: false,
    hashbang: false,
    quote_chars: NO_QUOTES,
    triple_quotes: false,
};

const CSS: Syntax = Syntax {
    line: &[],
    block: &[("/*", "*/")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const POWERSHELL: Syntax = Syntax {
    line: &["#"],
    block: &[("<#", "#>")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const BATCH: Syntax = Syntax {
    line: &["REM ", "rem ", "::"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const ASSEMBLY: Syntax = Syntax {
    line: &[";", "#"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const INI: Syntax = Syntax {
    line: &[";", "#"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const CONFIG: Syntax = Syntax {
    line: &["#", ";"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const HASKELL: Syntax = Syntax {
    line: &["--"],
    block: &[("{-", "-}")],
    nested: true,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const OCAML: Syntax = Syntax {
    line: &[],
    block: &[("(*", "*)")],
    nested: true,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const JULIA: Syntax = Syntax {
    line: &["#"],
    block: &[("#=", "=#")],
    nested: true,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const NIM: Syntax = Syntax {
    line: &["#"],
    block: &[("#[", "]#")],
    nested: true,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const NIX: Syntax = Syntax {
    line: &["#"],
    block: &[("/*", "*/")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const HCL: Syntax = Syntax {
    line: &["#", "//"],
    block: &[("/*", "*/")],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const WASM: Syntax = Syntax {
    line: &[";;"],
    block: &[("(;", ";)")],
    nested: true,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const FORTRAN: Syntax = Syntax {
    line: &["!"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const TEX: Syntax = Syntax {
    line: &["%"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const RST: Syntax = Syntax {
    line: &[".. "],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

const VHDL: Syntax = Syntax {
    line: &["--"],
    block: &[],
    nested: false,
    hashbang: false,
    quote_chars: QUOTES,
    triple_quotes: false,
};

/// Every language understood by the counter.
#[allow(clippy::upper_case_acronyms)] // The variants mirror official language names.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u16)]
pub enum Lang {
    Assembly,
    Batch,
    BibTeX,
    C,
    CSharp,
    CPlusPlus,
    CppHeader,
    CMake,
    COBOL,
    CSS,
    Clojure,
    ClojureScript,
    Config,
    Crystal,
    D,
    Dart,
    Dockerfile,
    EDN,
    EditorConfig,
    Elixir,
    Elm,
    Erlang,
    FSharp,
    Fish,
    Fortran,
    GitAttributes,
    Gitignore,
    Go,
    Gradle,
    GradleKotlin,
    GraphQL,
    Groovy,
    HCL,
    HTML,
    Haskell,
    INI,
    JSON,
    JSONC,
    Java,
    JavaScript,
    Julia,
    Just,
    Kotlin,
    Less,
    Lua,
    Makefile,
    Markdown,
    Meson,
    Nim,
    Nix,
    OCaml,
    ObjectiveC,
    ObjectiveCPlusPlus,
    Odin,
    PHP,
    Perl,
    PowerShell,
    Procfile,
    ProtocolBuffers,
    PureScript,
    Python,
    R,
    Ruby,
    Rust,
    SCSS,
    SQL,
    Sass,
    Scala,
    Shell,
    Starlark,
    Swift,
    SystemVerilog,
    TOML,
    TeX,
    Terraform,
    TypeScript,
    VHDL,
    Verilog,
    VisualBasic,
    WebAssemblyText,
    XML,
    YAML,
    Zig,
    ReStructuredText,
    /// Sentinel, never used as a language.
    Count,
}

pub const LANG_COUNT: usize = Lang::Count as usize;

/// All real language identifiers, in the canonical order used for lookup.
pub const ALL_LANGS: [Lang; 84] = [
    Lang::Assembly,
    Lang::Batch,
    Lang::BibTeX,
    Lang::C,
    Lang::CSharp,
    Lang::CPlusPlus,
    Lang::CppHeader,
    Lang::CMake,
    Lang::COBOL,
    Lang::CSS,
    Lang::Clojure,
    Lang::ClojureScript,
    Lang::Config,
    Lang::Crystal,
    Lang::D,
    Lang::Dart,
    Lang::Dockerfile,
    Lang::EDN,
    Lang::EditorConfig,
    Lang::Elixir,
    Lang::Elm,
    Lang::Erlang,
    Lang::FSharp,
    Lang::Fish,
    Lang::Fortran,
    Lang::GitAttributes,
    Lang::Gitignore,
    Lang::Go,
    Lang::Gradle,
    Lang::GradleKotlin,
    Lang::GraphQL,
    Lang::Groovy,
    Lang::HCL,
    Lang::HTML,
    Lang::Haskell,
    Lang::INI,
    Lang::JSON,
    Lang::JSONC,
    Lang::Java,
    Lang::JavaScript,
    Lang::Julia,
    Lang::Just,
    Lang::Kotlin,
    Lang::Less,
    Lang::Lua,
    Lang::Makefile,
    Lang::Markdown,
    Lang::Meson,
    Lang::Nim,
    Lang::Nix,
    Lang::OCaml,
    Lang::ObjectiveC,
    Lang::ObjectiveCPlusPlus,
    Lang::Odin,
    Lang::PHP,
    Lang::Perl,
    Lang::PowerShell,
    Lang::Procfile,
    Lang::ProtocolBuffers,
    Lang::PureScript,
    Lang::Python,
    Lang::R,
    Lang::Ruby,
    Lang::Rust,
    Lang::SCSS,
    Lang::SQL,
    Lang::Sass,
    Lang::Scala,
    Lang::Shell,
    Lang::Starlark,
    Lang::Swift,
    Lang::SystemVerilog,
    Lang::TOML,
    Lang::TeX,
    Lang::Terraform,
    Lang::TypeScript,
    Lang::VHDL,
    Lang::Verilog,
    Lang::VisualBasic,
    Lang::WebAssemblyText,
    Lang::XML,
    Lang::YAML,
    Lang::Zig,
    Lang::ReStructuredText,
];

impl Lang {
    pub fn name(self) -> &'static str {
        match self {
            Lang::Assembly => "Assembly",
            Lang::Batch => "Batch",
            Lang::BibTeX => "BibTeX",
            Lang::C => "C",
            Lang::CSharp => "C#",
            Lang::CPlusPlus => "C++",
            Lang::CppHeader => "C/C++ Header",
            Lang::CMake => "CMake",
            Lang::COBOL => "COBOL",
            Lang::CSS => "CSS",
            Lang::Clojure => "Clojure",
            Lang::ClojureScript => "ClojureScript",
            Lang::Config => "Config",
            Lang::Crystal => "Crystal",
            Lang::D => "D",
            Lang::Dart => "Dart",
            Lang::Dockerfile => "Dockerfile",
            Lang::EDN => "EDN",
            Lang::EditorConfig => "EditorConfig",
            Lang::Elixir => "Elixir",
            Lang::Elm => "Elm",
            Lang::Erlang => "Erlang",
            Lang::FSharp => "F#",
            Lang::Fish => "Fish",
            Lang::Fortran => "Fortran",
            Lang::GitAttributes => "Git attributes",
            Lang::Gitignore => "Gitignore",
            Lang::Go => "Go",
            Lang::Gradle => "Gradle",
            Lang::GradleKotlin => "Gradle Kotlin",
            Lang::GraphQL => "GraphQL",
            Lang::Groovy => "Groovy",
            Lang::HCL => "HCL",
            Lang::HTML => "HTML",
            Lang::Haskell => "Haskell",
            Lang::INI => "INI",
            Lang::JSON => "JSON",
            Lang::JSONC => "JSONC",
            Lang::Java => "Java",
            Lang::JavaScript => "JavaScript",
            Lang::Julia => "Julia",
            Lang::Just => "Just",
            Lang::Kotlin => "Kotlin",
            Lang::Less => "Less",
            Lang::Lua => "Lua",
            Lang::Makefile => "Makefile",
            Lang::Markdown => "Markdown",
            Lang::Meson => "Meson",
            Lang::Nim => "Nim",
            Lang::Nix => "Nix",
            Lang::OCaml => "OCaml",
            Lang::ObjectiveC => "Objective-C",
            Lang::ObjectiveCPlusPlus => "Objective-C++",
            Lang::Odin => "Odin",
            Lang::PHP => "PHP",
            Lang::Perl => "Perl",
            Lang::PowerShell => "PowerShell",
            Lang::Procfile => "Procfile",
            Lang::ProtocolBuffers => "Protocol Buffers",
            Lang::PureScript => "PureScript",
            Lang::Python => "Python",
            Lang::R => "R",
            Lang::Ruby => "Ruby",
            Lang::Rust => "Rust",
            Lang::SCSS => "SCSS",
            Lang::SQL => "SQL",
            Lang::Sass => "Sass",
            Lang::Scala => "Scala",
            Lang::Shell => "Shell",
            Lang::Starlark => "Starlark",
            Lang::Swift => "Swift",
            Lang::SystemVerilog => "SystemVerilog",
            Lang::TOML => "TOML",
            Lang::TeX => "TeX",
            Lang::Terraform => "Terraform",
            Lang::TypeScript => "TypeScript",
            Lang::VHDL => "VHDL",
            Lang::Verilog => "Verilog",
            Lang::VisualBasic => "Visual Basic",
            Lang::WebAssemblyText => "WebAssembly Text",
            Lang::XML => "XML",
            Lang::YAML => "YAML",
            Lang::Zig => "Zig",
            Lang::ReStructuredText => "reStructuredText",
            Lang::Count => unreachable!("Lang::Count has no name"),
        }
    }

    pub fn from_name(name: &str) -> Option<Lang> {
        ALL_LANGS
            .iter()
            .copied()
            .find(|lang| lang.name().eq_ignore_ascii_case(name))
    }

    pub fn syntax(self) -> &'static Syntax {
        match self {
            Lang::Assembly => &ASSEMBLY,
            Lang::Batch => &BATCH,
            Lang::BibTeX => &TEX,
            Lang::C
            | Lang::CSharp
            | Lang::CPlusPlus
            | Lang::CppHeader
            | Lang::D
            | Lang::Dart
            | Lang::Go
            | Lang::Gradle
            | Lang::GradleKotlin
            | Lang::Java
            | Lang::JavaScript
            | Lang::Less
            | Lang::ObjectiveC
            | Lang::ObjectiveCPlusPlus
            | Lang::ProtocolBuffers
            | Lang::SCSS
            | Lang::Sass
            | Lang::SystemVerilog
            | Lang::TypeScript
            | Lang::Verilog
            | Lang::Zig => &C_STYLE,
            Lang::Kotlin | Lang::Rust | Lang::Swift => &C_NESTED,
            Lang::CMake
            | Lang::Dockerfile
            | Lang::Elixir
            | Lang::Gitignore
            | Lang::GitAttributes
            | Lang::GraphQL
            | Lang::Just
            | Lang::Makefile
            | Lang::Procfile
            | Lang::R
            | Lang::Starlark
            | Lang::TOML
            | Lang::YAML => &HASH,
            Lang::CSS => &CSS,
            Lang::Config => &CONFIG,
            Lang::EDN => &EDN,
            Lang::EditorConfig => &INI,
            Lang::Fish | Lang::Perl | Lang::Ruby | Lang::Shell => &SHELL,
            Lang::Fortran => &FORTRAN,
            Lang::HCL | Lang::Terraform => &HCL,
            Lang::HTML | Lang::Markdown | Lang::XML => &MARKUP_COMMENT,
            Lang::Haskell => &HASKELL,
            Lang::INI => &INI,
            Lang::Julia => &JULIA,
            Lang::Lua => &LUA,
            Lang::Nim => &NIM,
            Lang::Nix => &NIX,
            Lang::OCaml => &OCAML,
            Lang::PowerShell => &POWERSHELL,
            Lang::Python => &PYTHON,
            Lang::SQL => &SQL,
            Lang::TeX => &TEX,
            Lang::VHDL => &VHDL,
            Lang::WebAssemblyText => &WASM,
            Lang::ReStructuredText => &RST,
            Lang::COBOL
            | Lang::Clojure
            | Lang::ClojureScript
            | Lang::Crystal
            | Lang::Elm
            | Lang::Erlang
            | Lang::FSharp
            | Lang::Groovy
            | Lang::JSON
            | Lang::JSONC
            | Lang::Meson
            | Lang::Odin
            | Lang::PHP
            | Lang::PureScript
            | Lang::Scala
            | Lang::VisualBasic => &NO_SYNTAX,
            Lang::Count => unreachable!("Lang::Count has no syntax"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_complete_and_consistently_ordered() {
        assert_eq!(ALL_LANGS.len(), LANG_COUNT);
        assert_eq!(LANG_COUNT, 84);

        for (index, language) in ALL_LANGS.iter().enumerate() {
            assert_eq!(*language as usize, index);
            assert!(!language.name().is_empty());
            assert_eq!(Lang::from_name(language.name()), Some(*language));

            let syntax = language.syntax();
            for marker in syntax.line {
                assert!(!marker.is_empty());
                assert!(marker.is_ascii());
            }
            for (open, close) in syntax.block {
                assert!(!open.is_empty());
                assert!(!close.is_empty());
                assert!(open.is_ascii());
                assert!(close.is_ascii());
            }
            assert!(syntax.quote_chars.is_ascii());
        }
    }

    #[test]
    fn display_names_are_unique_case_insensitively() {
        let mut names: Vec<_> = ALL_LANGS
            .iter()
            .map(|language| language.name().to_ascii_lowercase())
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LANG_COUNT);
    }
}
