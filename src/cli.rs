//! Command-line parsing.
//!
//! The option surface stays close to `loc.py`, with `--jobs` added for
//! controlling parallelism.  Parsing uses `OsString` so paths that are not
//! valid Unicode still work.

use std::ffi::OsString;
use std::iter::Peekable;
use std::path::PathBuf;

pub const PROGRAM: &str = "loc";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const HELP: &str = "\
Count source-code, comment-only and blank lines in a project.

Usage: loc [OPTIONS] [PATH]

Arguments:
  [PATH]  Project directory to scan [default: .]

Options:
      --format <FORMAT>        Output format [default: text]
                               [possible values: text, json, csv]
  -o, --output <FILE>          Write results to FILE instead of standard output
      --include <LANGS>        Include only comma-separated language names or
                               extensions (for example: C,Rust or c,rs)
      --exclude-dir <NAME>     Exclude a directory name (repeatable)
      --no-default-excludes    Do not exclude the built-in generated/dependency
                               directory list
      --hidden                 Include hidden files and directories
      --follow-symlinks        Follow symbolic links; directory cycles and
                               duplicate directory targets are visited once
      --max-file-size <MB>     Skip files larger than this size [default: 20]
      --show-errors            Show individual file read errors in text output
  -j, --jobs <N>               Worker threads; 0 selects automatically [default: 0]
      --version                Print version information and exit
  -h, --help                   Print this help and exit

Exit status:
  0  success
  1  an output or runtime error occurred
  2  invalid command-line arguments
";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Text,
    Json,
    Csv,
}

#[derive(Clone, Debug)]
pub struct Cli {
    pub path: PathBuf,
    pub format: Format,
    pub output: Option<PathBuf>,
    pub include: Option<String>,
    pub exclude_dirs: Vec<String>,
    pub no_default_excludes: bool,
    pub hidden: bool,
    pub follow_symlinks: bool,
    pub max_file_size_mb: f64,
    pub show_errors: bool,
    pub jobs: usize,
}

#[derive(Debug)]
pub enum Outcome {
    Run(Box<Cli>),
    Help,
    Version,
}

fn take_value<I>(args: &mut Peekable<I>, option: &str) -> Result<OsString, String>
where
    I: Iterator<Item = OsString>,
{
    args.next()
        .ok_or_else(|| format!("argument {option}: expected one argument"))
}

fn string_value<I>(
    args: &mut Peekable<I>,
    option: &str,
    inline: Option<&str>,
) -> Result<String, String>
where
    I: Iterator<Item = OsString>,
{
    match inline {
        Some(value) => Ok(value.to_string()),
        None => take_value(args, option)?
            .into_string()
            .map_err(|_| format!("argument {option}: value is not valid Unicode")),
    }
}

fn reject_inline(inline: Option<&str>, option: &str) -> Result<(), String> {
    if inline.is_some() {
        Err(format!("option {option} does not take a value"))
    } else {
        Ok(())
    }
}

fn parse_usize(value: &str, option: &str) -> Result<usize, String> {
    value.parse::<usize>().map_err(|_| {
        format!("invalid value {value:?} for {option}: expected a non-negative integer")
    })
}

pub fn parse_args<I>(argv: I) -> Result<Outcome, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = argv.into_iter().peekable();
    let _program = args.next();

    let mut path: Option<PathBuf> = None;
    let mut format = Format::Text;
    let mut output: Option<PathBuf> = None;
    let mut include: Option<String> = None;
    let mut exclude_dirs: Vec<String> = Vec::new();
    let mut no_default_excludes = false;
    let mut hidden = false;
    let mut follow_symlinks = false;
    let mut max_file_size_mb = 20.0;
    let mut show_errors = false;
    let mut jobs = 0usize;
    let mut positional_only = false;

    while let Some(argument) = args.next() {
        if positional_only {
            if path.replace(PathBuf::from(argument)).is_some() {
                return Err("unexpected extra path argument".to_string());
            }
            continue;
        }

        if argument == "--" {
            positional_only = true;
            continue;
        }

        let Some(text) = argument.to_str() else {
            if path.replace(PathBuf::from(argument)).is_some() {
                return Err("unexpected extra path argument".to_string());
            }
            continue;
        };

        if let Some(long) = text.strip_prefix("--") {
            let (name, inline) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };

            match name {
                "help" => {
                    reject_inline(inline, "--help")?;
                    return Ok(Outcome::Help);
                }
                "version" => {
                    reject_inline(inline, "--version")?;
                    return Ok(Outcome::Version);
                }
                "format" => {
                    let value = string_value(&mut args, "--format", inline)?;
                    format = match value.as_str() {
                        "text" => Format::Text,
                        "json" => Format::Json,
                        "csv" => Format::Csv,
                        _ => {
                            return Err(format!(
                                "invalid value {value:?} for --format: expected text, json or csv"
                            ));
                        }
                    };
                }
                "output" => {
                    let value = match inline {
                        Some(value) => PathBuf::from(value),
                        None => PathBuf::from(take_value(&mut args, "--output")?),
                    };
                    output = Some(value);
                }
                "include" => {
                    include = Some(string_value(&mut args, "--include", inline)?);
                }
                "exclude-dir" => {
                    exclude_dirs.push(string_value(&mut args, "--exclude-dir", inline)?);
                }
                "no-default-excludes" => {
                    reject_inline(inline, "--no-default-excludes")?;
                    no_default_excludes = true;
                }
                "hidden" => {
                    reject_inline(inline, "--hidden")?;
                    hidden = true;
                }
                "follow-symlinks" => {
                    reject_inline(inline, "--follow-symlinks")?;
                    follow_symlinks = true;
                }
                "max-file-size" => {
                    let value = string_value(&mut args, "--max-file-size", inline)?;
                    max_file_size_mb = value.parse::<f64>().map_err(|_| {
                        format!("invalid value {value:?} for --max-file-size: expected a number")
                    })?;
                }
                "show-errors" => {
                    reject_inline(inline, "--show-errors")?;
                    show_errors = true;
                }
                "jobs" => {
                    let value = string_value(&mut args, "--jobs", inline)?;
                    jobs = parse_usize(&value, "--jobs")?;
                }
                _ => return Err(format!("unrecognized argument: {text}")),
            }
            continue;
        }

        if text.starts_with('-') && text != "-" {
            if text == "-h" {
                return Ok(Outcome::Help);
            }
            if text == "-o" {
                output = Some(PathBuf::from(take_value(&mut args, "-o")?));
                continue;
            }
            if let Some(rest) = text.strip_prefix("-o") {
                let rest = rest.strip_prefix('=').unwrap_or(rest);
                output = Some(PathBuf::from(rest));
                continue;
            }
            if text == "-j" {
                let value = take_value(&mut args, "-j")?
                    .into_string()
                    .map_err(|_| "argument -j: value is not valid Unicode".to_string())?;
                jobs = parse_usize(&value, "-j")?;
                continue;
            }
            if let Some(rest) = text.strip_prefix("-j") {
                let rest = rest.strip_prefix('=').unwrap_or(rest);
                jobs = parse_usize(rest, "-j")?;
                continue;
            }
            return Err(format!("unrecognized argument: {text}"));
        }

        if path.replace(PathBuf::from(argument)).is_some() {
            return Err("unexpected extra path argument".to_string());
        }
    }

    if !max_file_size_mb.is_finite() || max_file_size_mb <= 0.0 {
        return Err("--max-file-size must be greater than zero and finite".to_string());
    }

    Ok(Outcome::Run(Box::new(Cli {
        path: path.unwrap_or_else(|| PathBuf::from(".")),
        format,
        output,
        include,
        exclude_dirs,
        no_default_excludes,
        hidden,
        follow_symlinks,
        max_file_size_mb,
        show_errors,
        jobs,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(OsString::from).collect()
    }

    fn run(values: &[&str]) -> Cli {
        match parse_args(args(values)).expect("parse arguments") {
            Outcome::Run(cli) => *cli,
            other => panic!("expected Run, got {other:?}"),
        }
    }

    #[test]
    fn parses_defaults() {
        let cli = run(&["loc"]);
        assert_eq!(cli.path, PathBuf::from("."));
        assert_eq!(cli.format, Format::Text);
        assert_eq!(cli.max_file_size_mb, 20.0);
        assert_eq!(cli.jobs, 0);
        assert!(!cli.hidden);
    }

    #[test]
    fn parses_options_in_long_and_attached_short_forms() {
        let cli = run(&[
            "loc",
            "project",
            "--format=json",
            "--exclude-dir",
            "generated",
            "--exclude-dir=vendor",
            "--include",
            "Rust,rs",
            "--hidden",
            "--follow-symlinks",
            "--max-file-size",
            "2.5",
            "--show-errors",
            "-o",
            "report.json",
            "-j8",
        ]);
        assert_eq!(cli.path, PathBuf::from("project"));
        assert_eq!(cli.format, Format::Json);
        assert_eq!(cli.output, Some(PathBuf::from("report.json")));
        assert_eq!(cli.include.as_deref(), Some("Rust,rs"));
        assert_eq!(cli.exclude_dirs, vec!["generated", "vendor"]);
        assert!(cli.hidden);
        assert!(cli.follow_symlinks);
        assert_eq!(cli.max_file_size_mb, 2.5);
        assert!(cli.show_errors);
        assert_eq!(cli.jobs, 8);
    }

    #[test]
    fn double_dash_ends_option_parsing() {
        let cli = run(&["loc", "--", "-strange-name"]);
        assert_eq!(cli.path, PathBuf::from("-strange-name"));
    }

    #[test]
    fn accepts_equals_after_short_options() {
        let cli = run(&["loc", "-o=report.json", "-j=3"]);
        assert_eq!(cli.output, Some(PathBuf::from("report.json")));
        assert_eq!(cli.jobs, 3);
    }

    #[test]
    fn rejects_bad_values_and_extra_paths() {
        assert!(parse_args(args(&["loc", "--format", "yaml"])).is_err());
        assert!(parse_args(args(&["loc", "--max-file-size", "0"])).is_err());
        assert!(parse_args(args(&["loc", "--max-file-size", "nan"])).is_err());
        assert!(parse_args(args(&["loc", "one", "two"])).is_err());
        assert!(parse_args(args(&["loc", "--hidden=true"])).is_err());
        assert!(parse_args(args(&["loc", "-j", "-1"])).is_err());
    }

    #[test]
    fn help_and_version_short_circuit() {
        assert!(matches!(
            parse_args(args(&["loc", "--help"])).unwrap(),
            Outcome::Help
        ));
        assert!(matches!(
            parse_args(args(&["loc", "--version"])).unwrap(),
            Outcome::Version
        ));
    }
}
