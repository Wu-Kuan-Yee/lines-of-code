#![forbid(unsafe_code)]

mod classify;
mod cli;
mod detection;
mod languages;
mod output;
mod paths;
mod scan;

use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use cli::{Format, Outcome};
use paths::{display_path, resolve_root};
use scan::{scan, IncludeFilter, ScanOptions};

fn write_stdout(bytes: &[u8]) -> io::Result<()> {
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    handle.write_all(bytes)?;
    handle.flush()
}

fn report_stdout_error(error: io::Error) -> ExitCode {
    if error.kind() == io::ErrorKind::BrokenPipe {
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "{}: error: cannot write to standard output: {error}",
            cli::PROGRAM
        );
        ExitCode::from(1)
    }
}

fn report_usage_error(message: &str) -> ExitCode {
    eprintln!("{}: error: {message}", cli::PROGRAM);
    eprintln!("Try '{} --help' for more information.", cli::PROGRAM);
    ExitCode::from(2)
}

fn report_runtime_error(message: &str) -> ExitCode {
    eprintln!("{}: error: {message}", cli::PROGRAM);
    ExitCode::from(1)
}

fn output_bytes(format: Format, root: &Path, report: &scan::Report, show_errors: bool) -> Vec<u8> {
    match format {
        Format::Text => output::render_text(root, report, show_errors).into_bytes(),
        Format::Json => output::render_json(root, report).into_bytes(),
        Format::Csv => output::render_csv(report).into_bytes(),
    }
}

fn run() -> ExitCode {
    let outcome = match cli::parse_args(env::args_os()) {
        Ok(outcome) => outcome,
        Err(message) => return report_usage_error(&message),
    };

    let cli = match outcome {
        Outcome::Help => {
            return match write_stdout(cli::HELP.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => report_stdout_error(error),
            };
        }
        Outcome::Version => {
            let text = format!("{} {}\n", cli::PROGRAM, cli::VERSION);
            return match write_stdout(text.as_bytes()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => report_stdout_error(error),
            };
        }
        Outcome::Run(cli) => cli,
    };

    let root = match resolve_root(cli.path.as_os_str()) {
        Ok(root) => root,
        Err(message) => return report_usage_error(&message),
    };

    let mut excluded_dirs = if cli.no_default_excludes {
        std::collections::HashSet::new()
    } else {
        ScanOptions::default_excluded_dirs()
    };
    for name in &cli.exclude_dirs {
        excluded_dirs.insert(name.clone());
    }

    let include = cli
        .include
        .as_deref()
        .and_then(IncludeFilter::from_argument);
    let options = ScanOptions {
        root: root.clone(),
        excluded_dirs,
        include_hidden: cli.hidden,
        follow_symlinks: cli.follow_symlinks,
        max_file_bytes: (cli.max_file_size_mb * 1024.0 * 1024.0) as u64,
        include,
        jobs: cli.jobs,
    };

    let report = scan(&options);
    let mut rendered = output_bytes(cli.format, &root, &report, cli.show_errors);

    if let Some(output_path) = &cli.output {
        if cli.format == Format::Csv {
            let mut with_bom = Vec::with_capacity(rendered.len() + 3);
            with_bom.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
            with_bom.extend_from_slice(&rendered);
            rendered = with_bom;
        }

        if let Err(error) = fs::write(output_path, &rendered) {
            return report_runtime_error(&format!(
                "cannot write {}: {error}",
                display_path(output_path)
            ));
        }

        let message = format!("Results written to: {}\n", display_path(output_path));
        return match write_stdout(message.as_bytes()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => report_stdout_error(error),
        };
    }

    match write_stdout(&rendered) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => report_stdout_error(error),
    }
}

fn main() -> ExitCode {
    run()
}
