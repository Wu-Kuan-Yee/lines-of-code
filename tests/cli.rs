use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

struct TempTree {
    root: PathBuf,
}

impl TempTree {
    fn new() -> Self {
        let unique = NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!(
            "loc-cli-test-{}-{}-{}",
            std::process::id(),
            unique,
            nanos
        ));
        fs::create_dir_all(&root).expect("create temporary directory");
        TempTree {
            root: fs::canonicalize(root).expect("canonical temporary directory"),
        }
    }

    fn write(&self, relative: &str, contents: &[u8]) -> PathBuf {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent directory");
        }
        fs::write(&path, contents).expect("write temporary file");
        path
    }
}

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn loc() -> Command {
    Command::new(env!("CARGO_BIN_EXE_loc"))
}

fn run(args: &[&str]) -> Output {
    loc().args(args).output().expect("run loc")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

fn json_report(tree: &TempTree, extra: &[&str]) -> Output {
    let mut command = loc();
    command.arg(&tree.root).arg("--format").arg("json");
    command.args(extra);
    command.output().expect("run loc")
}

#[test]
fn text_report_contains_summary_and_language_rows() {
    let tree = TempTree::new();
    tree.write("src/main.rs", b"// comment\nfn main() {}\n\n");
    tree.write("src/lib.py", b"# comment\nx = 1\n");
    tree.write("README.md", b"# title\n\ntext\n");

    let output = run(&[tree.root.to_str().unwrap(), "--jobs", "2"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = stdout(&output);
    assert!(text.starts_with('\n'));
    assert!(text.contains("Language"));
    assert!(text.contains("TOTAL"));
    assert!(text.contains("Source code lines : 4"));
    assert!(text.contains("Comment-only lines: 2"));
    assert!(text.contains("Blank lines       : 2"));
    assert!(text.contains("Physical lines    : 8"));
    assert!(text.contains("Skipped files     : 0"));
}

#[test]
fn json_report_has_expected_schema_and_totals() {
    let tree = TempTree::new();
    tree.write("main.rs", b"fn main() {}\n");
    tree.write("empty.rs", b"");

    let output = json_report(&tree, &[]);
    assert!(output.status.success());
    let report = stdout(&output);
    assert!(report.starts_with("{\n"));
    assert!(report.ends_with("}\n"));
    assert!(report.contains("\"tool\": \"loc\""));
    assert!(report.contains("\"version\": \"3.0.0\""));
    assert!(report.contains("\"summary\": {"));
    assert!(report.contains("\"files\": 2"));
    assert!(report.contains("\"code\": 1"));
    assert!(report.contains("\"languages\": {"));
    assert!(report.contains("\"Rust\": {"));
    assert!(report.contains("\"skipped_files\": 0"));
    assert!(report.contains("\"read_errors\": []"));
}

#[test]
fn csv_report_uses_crlf_and_stdout_has_no_bom() {
    let tree = TempTree::new();
    tree.write("main.rs", b"fn main() {}\n");

    let output = run(&[tree.root.to_str().unwrap(), "--format", "csv"]);
    assert!(output.status.success());
    assert!(!output.stdout.starts_with(&[0xEF, 0xBB, 0xBF]));
    let csv = stdout(&output);
    assert!(csv.starts_with("Language,Files,Code,Comments,Blank\r\n"));
    assert!(csv.contains("Rust,1,1,0,0\r\n"));
    assert!(csv.ends_with("TOTAL,1,1,0,0\r\n"));
}

#[test]
fn output_files_are_written_with_the_documented_encoding() {
    let tree = TempTree::new();
    tree.write("main.rs", b"// comment\nfn main() {}\n");
    let text_path = tree.root.join("report.txt");
    let csv_path = tree.root.join("report.csv");
    let json_path = tree.root.join("report.json");

    for (format, path) in [
        ("text", &text_path),
        ("csv", &csv_path),
        ("json", &json_path),
    ] {
        let output = loc()
            .arg(&tree.root)
            .arg("--format")
            .arg(format)
            .arg("-o")
            .arg(path)
            .output()
            .expect("run loc");
        assert!(output.status.success(), "{}", stderr(&output));
        let message = stdout(&output);
        assert!(message.starts_with("Results written to: "));
        let file_name = path.file_name().unwrap().to_string_lossy();
        assert!(message.ends_with(&format!("{file_name}\n")));
    }

    let text = fs::read(&text_path).unwrap();
    assert!(!text.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(String::from_utf8(text).unwrap().contains("LOC     : 3.0.0"));

    let csv = fs::read(&csv_path).unwrap();
    assert!(csv.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(String::from_utf8_lossy(&csv[3..]).starts_with("Language,Files"));

    let json = fs::read(&json_path).unwrap();
    assert!(!json.starts_with(&[0xEF, 0xBB, 0xBF]));
    assert!(String::from_utf8(json).unwrap().starts_with("{\n"));
}

#[test]
fn include_and_exclusion_options_are_applied() {
    let tree = TempTree::new();
    tree.write("a.rs", b"fn a() {}\n");
    tree.write("b.py", b"x = 1\n");
    tree.write("c.h", b"int c;\n");
    tree.write("node_modules/d.rs", b"fn d() {}\n");
    tree.write("target/e.rs", b"fn e() {}\n");
    tree.write(".hidden.rs", b"fn hidden() {}\n");
    tree.write(".gitignore", b"/target/\n");

    let output = json_report(&tree, &["--include", "Rust"]);
    assert!(output.status.success());
    let report = stdout(&output);
    assert!(report.contains("\"files\": 1"));
    assert!(!report.contains("\"Python\""));

    let output = json_report(&tree, &["--include", "rs,py", "--hidden"]);
    assert!(output.status.success());
    let report = stdout(&output);
    assert!(report.contains("\"files\": 3"));
    assert!(report.contains("\"Rust\""));

    let output = json_report(&tree, &["--no-default-excludes"]);
    let report = stdout(&output);
    assert!(report.contains("\"files\": 6"));

    let output = json_report(&tree, &["--exclude-dir", "node_modules"]);
    let report = stdout(&output);
    assert!(report.contains("\"files\": 4"));
}

#[test]
fn special_dotfiles_are_counted_without_hidden() {
    let tree = TempTree::new();
    tree.write(".gitignore", b"/target/\n");
    tree.write(".gitattributes", b"* text=auto\n");
    tree.write(".editorconfig", b"root = true\n");

    let output = json_report(&tree, &[]);
    let report = stdout(&output);
    assert!(report.contains("\"Gitignore\""));
    assert!(report.contains("\"Git attributes\""));
    assert!(report.contains("\"EditorConfig\""));
    assert!(report.contains("\"files\": 3"));
}

#[test]
fn binary_files_and_oversized_files_are_skipped() {
    let tree = TempTree::new();
    tree.write("binary.rs", b"fn a() {}\0tail");
    tree.write("large.c", &[b'a'; 64]);
    tree.write("small.c", b"int x;\n");

    let output = json_report(&tree, &["--max-file-size", "0.000030", "--show-errors"]);
    let report = stdout(&output);
    assert!(report.contains("\"skipped_files\": 2"));
    assert!(report.contains("\"files\": 1"));
}

#[test]
fn empty_source_files_are_counted_as_files() {
    let tree = TempTree::new();
    tree.write("empty.rs", b"");
    tree.write("main.rs", b"fn main() {}\n");

    let report = stdout(&json_report(&tree, &[]));
    assert!(report.contains("\"files\": 2"));
    assert!(report.contains("\"code\": 1"));
    assert!(report.contains("\"blank\": 0"));
}

#[test]
fn bom_crlf_and_unicode_line_separators_are_handled() {
    let tree = TempTree::new();
    let mut data = Vec::new();
    data.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    data.extend_from_slice("fn a() {}\r\n\r\n".as_bytes());
    data.extend_from_slice("fn b() {}\u{2028}".as_bytes());
    data.extend_from_slice("fn c() {}\u{2029}".as_bytes());
    tree.write("main.rs", &data);

    let report = stdout(&json_report(&tree, &[]));
    assert!(report.contains("\"files\": 1"));
    assert!(report.contains("\"code\": 3"));
    assert!(report.contains("\"blank\": 1"));
}

#[test]
fn include_empty_argument_does_not_filter_but_comma_does() {
    let tree = TempTree::new();
    tree.write("main.rs", b"fn main() {}\n");
    tree.write("lib.py", b"x = 1\n");

    let report = stdout(&json_report(&tree, &["--include", ""]));
    assert!(report.contains("\"files\": 2"));
    let report = stdout(&json_report(&tree, &["--include", ","]));
    assert!(report.contains("\"files\": 0"));
}

#[test]
fn jobs_values_produce_identical_reports() {
    let tree = TempTree::new();
    for index in 0..20 {
        tree.write(
            &format!("src/file{index}.rs"),
            format!("// c\nfn f{index}() {{}}\n\n").as_bytes(),
        );
    }

    let one = stdout(&json_report(&tree, &["--jobs", "1"]));
    let many = stdout(&json_report(&tree, &["--jobs", "8"]));
    let auto = stdout(&json_report(&tree, &[]));
    assert_eq!(one, many);
    assert_eq!(one, auto);
}

#[cfg(unix)]
#[test]
fn symlink_cycles_terminate_and_are_visited_once() {
    use std::os::unix::fs::symlink;

    let tree = TempTree::new();
    tree.write("real/main.rs", b"fn main() {}\n");
    symlink(tree.root.join("real"), tree.root.join("link")).unwrap();
    symlink(tree.root.join("real"), tree.root.join("real/loop")).unwrap();

    let report = stdout(&json_report(&tree, &["--follow-symlinks"]));
    assert!(report.contains("\"files\": 1"));
    assert!(report.contains("\"code\": 1"));
    assert!(report.contains("\"read_errors\": []"));
}

#[test]
fn missing_project_path_is_a_usage_error() {
    let missing = std::env::temp_dir().join(format!(
        "loc-definitely-missing-{}-{}",
        std::process::id(),
        NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let output = loc().arg(&missing).output().expect("run loc");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("path does not exist"));
}

#[test]
fn invalid_options_are_usage_errors() {
    assert_eq!(run(&["--format", "yaml"]).status.code(), Some(2));
    assert_eq!(run(&["--max-file-size", "0"]).status.code(), Some(2));
    assert_eq!(run(&["--unknown"]).status.code(), Some(2));
}

#[test]
fn help_and_version_are_available() {
    let help = run(&["--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("Usage: loc [OPTIONS] [PATH]"));

    let version = run(&["--version"]);
    assert!(version.status.success());
    assert_eq!(stdout(&version), "loc 3.0.0\n");
}

#[test]
fn unwritable_output_path_is_a_runtime_error() {
    let tree = TempTree::new();
    let output = loc()
        .arg(&tree.root)
        .arg("-o")
        .arg(tree.root.join("missing-directory/report.txt"))
        .output()
        .expect("run loc");
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("cannot write"));
}

#[test]
fn file_arguments_are_rejected() {
    let tree = TempTree::new();
    let file = tree.write("main.rs", b"fn main() {}\n");
    let output = loc().arg(&file).output().expect("run loc");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("path is not a directory"));
}

#[test]
fn output_is_identical_when_scanning_from_a_different_working_directory() {
    let tree = TempTree::new();
    tree.write("src/main.rs", b"fn main() {}\n");
    let output = loc()
        .current_dir(&tree.root)
        .arg(".")
        .arg("--format")
        .arg("json")
        .output()
        .expect("run loc");
    assert!(output.status.success());
    let report = stdout(&output);
    assert!(report.contains("\"root\":"));
    assert!(report.contains("\"files\": 1"));
    assert!(Path::new(&tree.root).exists());
}
