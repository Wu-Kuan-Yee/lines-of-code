//! Parallel project scanning.
//!
//! Discovery and classification share one dynamic work queue.  Directory
//! entries are turned into directory jobs and batches of file jobs, so a large
//! source tree can keep every worker busy without locking a shared result map.
//! Each worker accumulates counts locally and results are merged at the end.

use std::collections::{HashSet, VecDeque};
use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread;

use crate::classify::{classify, LineCounts};
use crate::detection::{identify, include_extension, is_special_filename};
use crate::languages::{Lang, ALL_LANGS, LANG_COUNT};

/// Directory names skipped unless `--no-default-excludes` is supplied.
pub const DEFAULT_EXCLUDED_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    ".bzr",
    ".idea",
    ".vscode",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
    ".nox",
    ".venv",
    "venv",
    "env",
    "node_modules",
    "bower_components",
    "target",
    "build",
    "dist",
    "out",
    "bin",
    "obj",
    "CMakeFiles",
    "cmake-build-debug",
    "cmake-build-release",
    "vendor",
    "third_party",
    "third-party",
    "coverage",
    "htmlcov",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".terraform",
    ".gradle",
];

const FILE_BATCH_SIZE: usize = 128;
const JOB_FLUSH_SIZE: usize = 64;
const MAX_WORKERS: usize = 256;
const READ_CHUNK_CAP: u64 = 4 * 1024 * 1024;
const BINARY_PROBE_LEN: usize = 8192;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub files: u64,
    pub code: u64,
    pub comments: u64,
    pub blank: u64,
}

impl Counts {
    fn add_line_counts(&mut self, lines: LineCounts) {
        self.files += 1;
        self.code += lines.code;
        self.comments += lines.comments;
        self.blank += lines.blank;
    }

    fn merge(&mut self, other: Counts) {
        self.files += other.files;
        self.code += other.code;
        self.comments += other.comments;
        self.blank += other.blank;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScanError {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct Report {
    totals: Vec<Counts>,
    pub skipped: u64,
    pub errors: Vec<ScanError>,
}

impl Report {
    fn new() -> Self {
        Report {
            totals: vec![Counts::default(); LANG_COUNT],
            skipped: 0,
            errors: Vec::new(),
        }
    }

    pub fn aggregate(&self) -> Counts {
        let mut sum = Counts::default();
        for counts in &self.totals {
            sum.merge(*counts);
        }
        sum
    }

    pub fn language_totals(&self) -> impl Iterator<Item = (Lang, Counts)> + '_ {
        ALL_LANGS.iter().copied().filter_map(move |lang| {
            let counts = self.totals[lang as usize];
            (counts.files > 0).then_some((lang, counts))
        })
    }

    pub fn sort_errors(&mut self) {
        self.errors.sort_by(|left, right| {
            left.path
                .cmp(&right.path)
                .then_with(|| left.message.cmp(&right.message))
        });
    }
}

/// Language-name and extension filter built from `--include`.
#[derive(Clone, Debug)]
pub struct IncludeFilter {
    allowed_languages: Vec<bool>,
    extensions: HashSet<String>,
}

impl IncludeFilter {
    /// `None` (or an empty argument) means no filter.  A non-empty argument
    /// that contains no usable tokens filters every file, matching the
    /// reference implementation.
    pub fn from_argument(raw: &str) -> Option<IncludeFilter> {
        if raw.is_empty() {
            return None;
        }

        let tokens: Vec<String> = raw
            .split(',')
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .map(str::to_lowercase)
            .collect();

        let mut allowed_languages = vec![false; LANG_COUNT];
        for token in &tokens {
            if let Some(lang) = Lang::from_name(token) {
                allowed_languages[lang as usize] = true;
            }
        }

        Some(IncludeFilter {
            allowed_languages,
            extensions: tokens.into_iter().collect(),
        })
    }

    fn allows(&self, language: Lang, file_name: &OsStr) -> bool {
        if self.allowed_languages[language as usize] {
            return true;
        }
        match include_extension(file_name) {
            Some(extension) => self.extensions.contains(&extension),
            None => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ScanOptions {
    pub root: PathBuf,
    pub excluded_dirs: HashSet<String>,
    pub include_hidden: bool,
    pub follow_symlinks: bool,
    pub max_file_bytes: u64,
    pub include: Option<IncludeFilter>,
    pub jobs: usize,
}

impl ScanOptions {
    pub fn default_excluded_dirs() -> HashSet<String> {
        DEFAULT_EXCLUDED_DIRS
            .iter()
            .map(|name| (*name).to_string())
            .collect()
    }
}

#[derive(Clone, Debug)]
struct FileCandidate {
    path: PathBuf,
    language: Lang,
}

enum Job {
    Dir(PathBuf),
    Files(Vec<FileCandidate>),
}

struct QueueState {
    jobs: VecDeque<Job>,
    outstanding: usize,
}

struct Shared {
    state: Mutex<QueueState>,
    work: Condvar,
    visited: Option<Mutex<HashSet<PathBuf>>>,
}

impl Shared {
    fn new(root: PathBuf, follow_symlinks: bool) -> Self {
        let mut jobs = VecDeque::new();
        jobs.push_back(Job::Dir(root.clone()));
        let visited = follow_symlinks.then(|| {
            let mut set = HashSet::new();
            set.insert(root);
            Mutex::new(set)
        });
        Shared {
            state: Mutex::new(QueueState {
                jobs,
                outstanding: 1,
            }),
            work: Condvar::new(),
            visited,
        }
    }

    fn push_jobs(&self, jobs: Vec<Job>) {
        if jobs.is_empty() {
            return;
        }
        {
            let mut state = lock(&self.state);
            state.outstanding += jobs.len();
            state.jobs.extend(jobs);
        }
        self.work.notify_all();
    }

    fn pop(&self) -> Option<Job> {
        let mut state = lock(&self.state);
        loop {
            if let Some(job) = state.jobs.pop_front() {
                return Some(job);
            }
            if state.outstanding == 0 {
                return None;
            }
            state = self
                .work
                .wait(state)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        }
    }

    fn finish_job(&self) {
        let done = {
            let mut state = lock(&self.state);
            state.outstanding -= 1;
            state.outstanding == 0
        };
        if done {
            self.work.notify_all();
        }
    }

    fn allow_directory(&self, path: &Path) -> std::io::Result<bool> {
        let Some(visited) = &self.visited else {
            return Ok(true);
        };
        let canonical = fs::canonicalize(path)?;
        Ok(lock(visited).insert(canonical))
    }
}

struct JobGuard<'a> {
    shared: &'a Shared,
}

impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        self.shared.finish_job();
    }
}

struct WorkerStats {
    totals: Vec<Counts>,
    skipped: u64,
    errors: Vec<ScanError>,
}

impl WorkerStats {
    fn new() -> Self {
        WorkerStats {
            totals: vec![Counts::default(); LANG_COUNT],
            skipped: 0,
            errors: Vec::new(),
        }
    }

    fn add_file(&mut self, language: Lang, lines: LineCounts) {
        self.totals[language as usize].add_line_counts(lines);
    }

    fn skip(&mut self) {
        self.skipped += 1;
    }

    fn error(&mut self, path: &Path, error: &std::io::Error) {
        self.errors.push(ScanError {
            path: path.to_path_buf(),
            message: error.to_string(),
        });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn is_hidden_name(name: &OsStr) -> bool {
    name.as_encoded_bytes().first() == Some(&b'.')
}

fn is_excluded_dir(name: &OsStr, options: &ScanOptions) -> bool {
    name.to_str()
        .is_some_and(|name| options.excluded_dirs.contains(name))
}

fn directory_is_skipped(name: &OsStr, options: &ScanOptions) -> bool {
    is_excluded_dir(name, options) || (!options.include_hidden && is_hidden_name(name))
}

fn file_language(name: &OsStr, options: &ScanOptions) -> Option<Lang> {
    if !options.include_hidden && is_hidden_name(name) && !is_special_filename(name) {
        return None;
    }
    let language = identify(name)?;
    if let Some(include) = &options.include {
        if !include.allows(language, name) {
            return None;
        }
    }
    Some(language)
}

fn enqueue_directory(
    path: PathBuf,
    name: &OsStr,
    options: &ScanOptions,
    shared: &Shared,
    stats: &mut WorkerStats,
    jobs: &mut Vec<Job>,
) {
    if directory_is_skipped(name, options) {
        return;
    }
    if options.follow_symlinks {
        match shared.allow_directory(&path) {
            Ok(true) => {}
            Ok(false) => return,
            Err(error) => {
                stats.error(&path, &error);
                return;
            }
        }
    }
    jobs.push(Job::Dir(path));
}

fn enqueue_file(
    path: PathBuf,
    name: &OsStr,
    options: &ScanOptions,
    batch: &mut Vec<FileCandidate>,
    jobs: &mut Vec<Job>,
) {
    if let Some(language) = file_language(name, options) {
        batch.push(FileCandidate { path, language });
        if batch.len() >= FILE_BATCH_SIZE {
            jobs.push(Job::Files(std::mem::take(batch)));
        }
    }
}

fn flush_jobs(shared: &Shared, jobs: &mut Vec<Job>, batch: &mut Vec<FileCandidate>) {
    if !batch.is_empty() {
        jobs.push(Job::Files(std::mem::take(batch)));
    }
    if !jobs.is_empty() {
        shared.push_jobs(std::mem::take(jobs));
    }
}

fn process_directory(
    directory: &Path,
    options: &ScanOptions,
    shared: &Shared,
    stats: &mut WorkerStats,
) {
    let reader = match fs::read_dir(directory) {
        Ok(reader) => reader,
        Err(error) => {
            stats.error(directory, &error);
            return;
        }
    };

    let mut jobs: Vec<Job> = Vec::new();
    let mut batch: Vec<FileCandidate> = Vec::new();

    for entry_result in reader {
        let entry = match entry_result {
            Ok(entry) => entry,
            Err(error) => {
                stats.error(directory, &error);
                continue;
            }
        };
        let path = entry.path();
        let name = entry.file_name();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(error) => {
                stats.error(&path, &error);
                continue;
            }
        };

        if file_type.is_dir() {
            enqueue_directory(path, &name, options, shared, stats, &mut jobs);
        } else if file_type.is_file() {
            enqueue_file(path, &name, options, &mut batch, &mut jobs);
        } else if file_type.is_symlink() && options.follow_symlinks {
            match fs::metadata(&path) {
                Ok(metadata) if metadata.is_dir() => {
                    enqueue_directory(path, &name, options, shared, stats, &mut jobs);
                }
                Ok(metadata) if metadata.is_file() => {
                    enqueue_file(path, &name, options, &mut batch, &mut jobs);
                }
                Ok(_) => {}
                Err(_) => {
                    // A dangling link is still a file candidate when its name
                    // identifies a language; opening it will report the error.
                    enqueue_file(path, &name, options, &mut batch, &mut jobs);
                }
            }
        }

        if jobs.len() >= JOB_FLUSH_SIZE {
            flush_jobs(shared, &mut jobs, &mut batch);
        }
    }

    flush_jobs(shared, &mut jobs, &mut batch);
}

fn process_file(
    candidate: &FileCandidate,
    options: &ScanOptions,
    stats: &mut WorkerStats,
    buffer: &mut Vec<u8>,
) {
    let mut file = match fs::File::open(&candidate.path) {
        Ok(file) => file,
        Err(error) => {
            stats.skip();
            stats.error(&candidate.path, &error);
            return;
        }
    };
    let metadata = match file.metadata() {
        Ok(metadata) => metadata,
        Err(error) => {
            stats.skip();
            stats.error(&candidate.path, &error);
            return;
        }
    };
    if metadata.len() > options.max_file_bytes {
        stats.skip();
        return;
    }

    buffer.clear();
    let reserve = metadata.len().min(READ_CHUNK_CAP) as usize;
    if buffer.capacity() < reserve {
        buffer.reserve(reserve);
    }

    let mut limited = (&mut file).take(options.max_file_bytes.saturating_add(1));
    if let Err(error) = limited.read_to_end(buffer) {
        stats.skip();
        stats.error(&candidate.path, &error);
        return;
    }
    if buffer.len() as u64 > options.max_file_bytes {
        stats.skip();
        return;
    }
    if buffer[..buffer.len().min(BINARY_PROBE_LEN)]
        .iter()
        .any(|&byte| byte == 0)
    {
        stats.skip();
        return;
    }

    let lines = classify(&buffer, candidate.language.syntax());
    stats.add_file(candidate.language, lines);

    if buffer.capacity() as u64 > READ_CHUNK_CAP {
        *buffer = Vec::new();
    }
}

fn worker(shared: &Shared, options: &ScanOptions) -> WorkerStats {
    let mut stats = WorkerStats::new();
    let mut buffer = Vec::new();

    while let Some(job) = shared.pop() {
        let _guard = JobGuard { shared };
        match job {
            Job::Dir(directory) => {
                process_directory(&directory, options, shared, &mut stats);
            }
            Job::Files(files) => {
                for candidate in files {
                    process_file(&candidate, options, &mut stats, &mut buffer);
                }
            }
        }
    }

    stats
}

fn resolve_workers(requested: usize) -> usize {
    let automatic = thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    let workers = if requested == 0 { automatic } else { requested };
    workers.clamp(1, MAX_WORKERS)
}

fn run_workers(shared: &Shared, options: &ScanOptions, workers: usize) -> Vec<WorkerStats> {
    if workers == 1 {
        return vec![worker(shared, options)];
    }

    thread::scope(|scope| {
        let mut handles = Vec::with_capacity(workers);
        for _ in 0..workers {
            let builder = thread::Builder::new()
                .name("loc-worker".to_string())
                .stack_size(1024 * 1024);
            match builder.spawn_scoped(scope, || worker(shared, options)) {
                Ok(handle) => handles.push(handle),
                Err(_) => break,
            }
        }

        if handles.is_empty() {
            return vec![worker(shared, options)];
        }

        handles
            .into_iter()
            .map(|handle| match handle.join() {
                Ok(stats) => stats,
                Err(payload) => std::panic::resume_unwind(payload),
            })
            .collect()
    })
}

/// Scan `options.root` and return per-language counts plus diagnostics.
///
/// The root is expected to be an existing, canonical directory.  Errors while
/// reading directories are recorded without aborting the scan.
pub fn scan(options: &ScanOptions) -> Report {
    let workers = resolve_workers(options.jobs);
    let shared = Shared::new(options.root.clone(), options.follow_symlinks);
    let worker_stats = run_workers(&shared, options, workers);

    let mut report = Report::new();
    for stats in worker_stats {
        report.skipped += stats.skipped;
        report.errors.extend(stats.errors);
        for (total, local) in report.totals.iter_mut().zip(stats.totals) {
            total.merge(local);
        }
    }
    report.sort_errors();
    report
}

#[cfg(test)]
mod tests {
    use super::*;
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
                "loc-test-{}-{}-{}",
                std::process::id(),
                unique,
                nanos
            ));
            fs::create_dir_all(&root).expect("create temporary directory");
            TempTree {
                root: fs::canonicalize(root).expect("canonical temporary directory"),
            }
        }

        fn write(&self, relative: &str, contents: &[u8]) {
            let path = self.root.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).expect("create parent directory");
            }
            fs::write(path, contents).expect("write temporary file");
        }
    }

    impl Drop for TempTree {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn options(root: &Path) -> ScanOptions {
        ScanOptions {
            root: root.to_path_buf(),
            excluded_dirs: ScanOptions::default_excluded_dirs(),
            include_hidden: false,
            follow_symlinks: false,
            max_file_bytes: 20 * 1024 * 1024,
            include: None,
            jobs: 4,
        }
    }

    #[test]
    fn scans_and_aggregates_languages() {
        let tree = TempTree::new();
        tree.write("main.rs", b"// comment\nfn main() {}\n\n");
        tree.write("lib.py", b"# comment\nx = 1\n");
        tree.write("README.md", b"# title\n\ntext\n");
        tree.write("target/generated.rs", b"fn ignored() {}\n");
        tree.write(".hidden.rs", b"fn hidden() {}\n");

        let report = scan(&options(&tree.root));
        assert_eq!(report.skipped, 0);
        assert!(report.errors.is_empty());
        let aggregate = report.aggregate();
        assert_eq!(aggregate.files, 3);
        assert_eq!(aggregate.code, 4);
        assert_eq!(aggregate.comments, 2);
        assert_eq!(aggregate.blank, 2);

        let totals: Vec<_> = report.language_totals().collect();
        assert!(totals.contains(&(
            Lang::Rust,
            Counts {
                files: 1,
                code: 1,
                comments: 1,
                blank: 1
            }
        )));
        assert!(totals.contains(&(
            Lang::Python,
            Counts {
                files: 1,
                code: 1,
                comments: 1,
                blank: 0
            }
        )));
    }

    #[test]
    fn skips_binary_and_oversized_files() {
        let tree = TempTree::new();
        tree.write("binary.rs", b"fn a() {}\0tail");
        tree.write("large.c", &vec![b'a'; 64]);
        tree.write("small.c", b"int x;\n");

        let mut config = options(&tree.root);
        config.max_file_bytes = 32;
        let report = scan(&config);
        assert_eq!(report.skipped, 2);
        assert_eq!(report.aggregate().files, 1);
    }

    #[test]
    fn include_filter_matches_names_and_extensions() {
        let tree = TempTree::new();
        tree.write("a.rs", b"fn a() {}\n");
        tree.write("b.py", b"x = 1\n");
        tree.write("c.h", b"int c;\n");
        tree.write("d.rs", b"fn d() {}\n");

        let mut config = options(&tree.root);
        config.include = IncludeFilter::from_argument("rs");
        let report = scan(&config);
        assert_eq!(report.aggregate().files, 2);
        assert_eq!(report.aggregate().code, 2);

        config.include = IncludeFilter::from_argument("Python");
        let report = scan(&config);
        assert_eq!(report.aggregate().files, 1);

        config.include = IncludeFilter::from_argument("c");
        let report = scan(&config);
        assert_eq!(report.aggregate().files, 0);
    }

    #[test]
    fn hidden_and_custom_exclusions_are_configurable() {
        let tree = TempTree::new();
        tree.write("visible.rs", b"fn visible() {}\n");
        tree.write(".hidden.rs", b"fn hidden() {}\n");
        tree.write("node_modules/mod.rs", b"fn module() {}\n");

        let mut config = options(&tree.root);
        config.include_hidden = true;
        config.excluded_dirs.clear();
        let report = scan(&config);
        assert_eq!(report.aggregate().files, 3);

        config.include_hidden = false;
        config.excluded_dirs.insert("node_modules".to_string());
        let report = scan(&config);
        assert_eq!(report.aggregate().files, 1);
    }

    #[test]
    fn unreadable_directory_is_reported_without_aborting() {
        let tree = TempTree::new();
        tree.write("ok.rs", b"fn ok() {}\n");
        let missing = tree.root.join("missing");
        let report = {
            let config = options(&missing);
            scan(&config)
        };
        assert_eq!(report.aggregate().files, 0);
        assert_eq!(report.errors.len(), 1);
    }
}
