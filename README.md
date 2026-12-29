# loc

`loc` is a fast, dependency-free source code line counter written in Rust. It
counts physical source, comment-only and blank lines in a source tree and
reports results as text, JSON or CSV.

It is a performance-oriented rewrite of the `loc.py` 2.0.0 line counter. The
language table, comment grammar, filters and counting rules are kept
compatible, while traversal, parsing and reporting have been redesigned for
large repositories.

## Highlights

- **Fast by construction.** Files are read into reusable byte buffers, parsed
  without decode-then-reparse passes, and classified with byte-level dispatch.
  A dynamic work queue distributes directory discovery and file batches across
  all available CPU cores.
- **Dependency-free and small.** The crate uses only the Rust standard library.
  There are no C dependencies, no build scripts and no third-party crates. The
  crate forbids unsafe code.
- **Portable.** The same source builds across 32-bit and 64-bit targets, little
  and big endian, glibc and musl, Windows, macOS, Linux, BSD, Solaris/illumos
  and OpenHarmony/HarmonyOS NEXT toolchains. See [Portability](#portability).
- **Robust paths and encodings.** Non-UTF-8 Unix paths are handled through
  `OsStr`, UTF-8 BOMs are stripped, invalid UTF-8 never aborts a scan, and
  Windows verbatim paths are handled internally.
- **Deterministic reports.** Counts are independent of worker scheduling, and
  ties are ordered by language name. Output schemas and exit codes are stable.
- **Safe traversal.** Directory walking is iterative, hidden and excluded
  directories are pruned before descent, symlink cycles are detected, and
  unreadable files or directories are reported without aborting the scan.

## Quick start

Requires Rust 1.74 or newer.

```sh
cargo build --release --locked
./target/release/loc .
```

On Windows the executable is `target\release\loc.exe`.

To install the command into Cargo's binary directory:

```sh
cargo install --path . --locked
```

## Usage

```text
loc [OPTIONS] [PATH]
```

`PATH` defaults to the current directory. A project path can be a directory
name, a relative path, an absolute path, or `~` / `~/...` for the current user's
home directory (`~\...` is also accepted on Windows). `~user` forms are left to
the invoking shell.

```sh
# Current directory, text report
loc

# JSON report written to a file
loc ../my-project --format json -o reports/loc.json

# Only Rust and Python, with an extra directory exclusion
loc . --include Rust,Python --exclude-dir generated

# Include hidden files and scan with one worker
loc . --hidden --jobs 1

# Follow symlinks (cycles and repeated directory targets are visited once)
loc . --follow-symlinks
```

Run `loc --help` for the complete option reference. The main options are:

| Option | Purpose |
| --- | --- |
| `--format <FORMAT>` | `text` (default), `json` or `csv` |
| `-o, --output <FILE>` | Write the report to a file and print a short confirmation |
| `--include <LANGS>` | Comma-separated language names or extensions |
| `--exclude-dir <NAME>` | Exclude an exact directory name; repeatable |
| `--no-default-excludes` | Disable the built-in generated/dependency directory list |
| `--hidden` | Include dot-prefixed files and directories |
| `--follow-symlinks` | Follow symbolic links while preventing directory cycles |
| `--max-file-size <MB>` | Skip files larger than this size; default `20` |
| `--show-errors` | Print individual read errors in text reports |
| `-j, --jobs <N>` | Worker threads; `0` selects automatically (the default) |

Exit status is `0` on success, `1` for an output/runtime error and `2` for an
invalid command line or invalid project path.

### Include and exclude semantics

`--include` matches either a language name or a file extension,
case-insensitively. For example, `--include Rust,Python` and `--include rs,py`
refer to the same two languages. A language name such as `C/C++ Header` must be
quoted if it contains shell-special characters. The empty argument does not
filter anything; a non-empty argument with no usable tokens (for example `,`)
filters every file. This matches the reference tool.

`--exclude-dir` and the default exclusions compare the exact directory name,
not a path or glob. Built-in exclusions are:

```text
.git .hg .svn .bzr .idea .vscode __pycache__
.pytest_cache .mypy_cache .ruff_cache .tox .nox .venv venv env
node_modules bower_components target build dist out bin obj
CMakeFiles cmake-build-debug cmake-build-release
vendor third_party third-party coverage htmlcov
.next .nuxt .svelte-kit .terraform .gradle
```

## Counting rules

- A **code line** is a non-empty line containing source text.
- A **comment-only line** is a non-empty line whose only non-whitespace content
  belongs to a comment.
- A **blank line** is empty, or contains only whitespace when no block comment or
  multi-line string is open.
- A line with both source and a comment is counted as code.
- Strings are treated as source. Comment markers inside strings do not open
  comments.
- Block-comment and string state is carried across physical lines. Nested block
  comments are recognized only for languages that define them.
- A shebang on the first line is a comment for languages that declare one.
- Empty physical lines are blank even while a block comment or multi-line string
  is open. Non-empty lines in those states are comment-only or code.
- A trailing line separator does not create an additional empty line.

Physical line boundaries follow Python's `str.splitlines`: LF, CR, CRLF,
vertical tab, form feed, the C0 information separators (`U+001C`–`U+001E`), NEL
(`U+0085`), `U+2028` and `U+2029` all start a new line. Other Unicode whitespace
is recognized where Python's `str.isspace()` recognizes it.

This is a practical source-tree estimator, not a compiler-grade parser. The
comment grammar is intentionally identical to `loc.py` 2.0.0, including its
known limitations for languages without a comment definition in that table.

## Language detection

The tool recognizes 84 languages. Detection is based on the final path
component:

1. A small case-sensitive table of well-known file names (`Makefile`,
   `CMakeLists.txt`, `meson.build`, `Dockerfile`, `.gitignore`,
   `.gitattributes`, `.editorconfig`, and others) is consulted first.
2. The compound suffix `.gradle.kts` is checked before ordinary suffixes.
3. The final extension is matched case-insensitively.

Some extensions are ambiguous and intentionally use the reference tool's
conventional mapping: `.h` is `C/C++ Header`, `.m` is `Objective-C`, `.v` is
`Verilog`, `.s`/`.S` are `Assembly`, `.t` is `Perl`, and `.r`/`.R` are `R`.

Dot-prefixed files are skipped unless `--hidden` is given, except for the
well-known dotfiles in the special-name table (`.gitignore`, `.gitattributes`
and `.editorconfig`). Hidden directories are skipped for all names.

## Input handling

- Files are read up to `--max-file-size` MiB (default 20). Larger files are
  counted as skipped.
- A file with a NUL byte in its first 8192 bytes is treated as binary and
  skipped.
- Text is interpreted as UTF-8. A leading UTF-8 BOM is ignored. Invalid byte
  sequences are treated as non-whitespace source, matching the replacement
  character produced by the reference decoder.
- UTF-16 and other encodings containing NUL bytes are therefore skipped as
  binary.
- File metadata and reads are performed through an opened file handle. A file
  that grows past the configured limit during a read is skipped rather than
  partially counted.
- Symbolic links are skipped by default. With `--follow-symlinks`, link targets
  are followed and canonical directory targets are visited once; file links are
  counted at each reached path.

## Output formats

### Text

The text report prints a table ordered by code lines, then file count, then
language name. Numbers are grouped with commas. A summary follows the table,
including physical lines and skipped files. Individual read errors are shown
only with `--show-errors`.

### JSON

The JSON report contains:

```json
{
  "tool": "loc",
  "version": "3.0.0",
  "root": "/absolute/project/path",
  "summary": {
    "files": 0,
    "code": 0,
    "comments": 0,
    "blank": 0
  },
  "languages": {},
  "skipped_files": 0,
  "read_errors": []
}
```

`languages` is an object keyed by language name, each value having `files`,
`code`, `comments` and `blank`. Keys are ordered case-insensitively by language
name. `read_errors` entries have `file` and `error` fields. JSON output is UTF-8
with raw non-ASCII text and a trailing newline.

### CSV

The CSV report has the columns `Language,Files,Code,Comments,Blank`, rows in
case-insensitive language order, and a final `TOTAL` row. Fields use RFC 4180
style quoting where needed and records end with CRLF. Standard output has no
byte-order mark; a file written with `-o` starts with a UTF-8 BOM, matching the
reference tool's spreadsheet-friendly output.

## Compatibility with loc.py 2.0.0

The language table, extension mapping, default exclusions, comment grammar,
filters and counting rules are preserved. Reports for a project match the
reference tool's counts. The intentional differences are:

| Area | `loc` |
| --- | --- |
| Version/tool identifier | `loc` 3.0.0 and JSON `"tool": "loc"` |
| Parallelism | New `--jobs` option; automatic by default |
| Ties and traversal | Language ties are ordered by name for deterministic output |
| Symlinks | `--follow-symlinks` avoids directory cycles and repeated canonical directory targets |
| Directory errors | Directory read failures are reported as read errors instead of being ignored |
| Paths | `~` and `~/...` are expanded without account-database lookups; `~user` is left to the shell |
| Output errors | Report/IO failures produce a diagnostic and exit status `1` instead of a traceback |
| Text line endings | Text and JSON use LF on every platform; CSV uses CRLF |
| Very large limits | Non-finite `--max-file-size` values are rejected |
| Console output | Output is UTF-8; the console's own encoding settings still apply |

`loc.py` warns that following symlinks can visit files more than once. `loc`
deduplicates canonical directory targets, so a link to an already-visited
directory is not descended again; this makes cycles finite.

## Performance

The hot path works directly on bytes. A UTF-8 decode of the whole file is never
allocated. For each syntax, the classifier builds small 128-bit lead-byte masks
once per file; ordinary source bytes can then skip comment and quote tests.
Block and quote state are tracked as small scalars, and non-ASCII whitespace is
checked only when a byte can actually begin such a code point.

Work is organized as a dynamic queue of directory jobs and batches of up to 128
file jobs. Every worker keeps its own language counters and error list, so the
hot path never locks a shared result map. Read buffers are reused per worker and
capped at 4 MiB retained capacity. Results are merged and sorted once at the
end.

A local comparison on a synthetic 20,000-file, 122 MB source tree completed in
roughly 0.1 seconds with the release build, versus roughly 26 seconds for the
Python reference on the same tree. A single 64 MiB Rust-like file took roughly
0.17 seconds versus roughly 21 seconds. These numbers are illustrative; absolute
timings depend on CPU count, storage and filesystem state. To reproduce locally:

```sh
cargo build --release --locked
hyperfine './target/release/loc /path/to/large-tree' \
  'python3 /path/to/loc.py /path/to/large-tree'
```

## Portability

`loc` uses only `std` filesystem, I/O, threading and path APIs. There are no
platform-specific dependencies, no FFI, no build scripts and no unsafe code.
The only conditional compilation in production code is Windows-specific display
of `\\?\` path prefixes; home-directory resolution also consults Windows
environment variables.

The source is designed to build wherever the Rust standard library provides
filesystem, thread and process APIs. Examples of supported targets include:

| Platform family | Architectures and representative Rust targets |
| --- | --- |
| Windows | x86_64 (`x86_64-pc-windows-msvc`, `x86_64-pc-windows-gnu`), ARM64 (`aarch64-pc-windows-msvc`), 32-bit x86 (`i686-pc-windows-msvc`) |
| macOS | x86_64 (`x86_64-apple-darwin`), Apple silicon (`aarch64-apple-darwin`) |
| Linux | x86_64, AArch64, i686, Armv7, POWER8/9 little endian, s390x, RISC-V 64, LoongArch64; glibc and, where available, musl targets; this covers distributions and derivatives such as Ubuntu, Debian, Fedora, Arch Linux and Pop!_OS |
| FreeBSD | x86_64, AArch64, Armv7, POWER64LE and others |
| NetBSD / OpenBSD / DragonFly BSD | x86_64; NetBSD also AArch64, SPARC64 and RISC-V 64; OpenBSD also AArch64, RISC-V 64 and SPARC64 |
| Solaris and illumos | x86_64 and SPARC V9 Solaris; x86_64 and AArch64 illumos |
| OpenHarmony / HarmonyOS NEXT | AArch64, Armv7 and x86_64 (`aarch64-unknown-linux-ohos`, `armv7-unknown-linux-ohos`, `x86_64-unknown-linux-ohos`); LoongArch64 is available as a newer Tier 3 target |

Rust target tiers and target availability change between Rust releases. A
target with a full standard library is sufficient; no source changes are
needed. Tier 3 targets without a distributed `std` can be built on a nightly
toolchain with `-Z build-std`.

Cross-compiling is the normal Cargo workflow once the target's linker and
sysroot are configured. For example:

```sh
rustup target add aarch64-unknown-linux-ohos
cargo build --release --locked --target aarch64-unknown-linux-ohos
```

For a statically linked Linux binary, use a musl target such as
`x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`. Windows MSVC
builds require the Visual Studio C++ build tools; MinGW targets require a
matching toolchain. Cross builds require an appropriate linker for the target
(and the HarmonyOS Native SDK for OpenHarmony targets). Configure those in
`.cargo/config.toml` or through the corresponding `CARGO_TARGET_*_LINKER`
environment variable; none is required for a native build.

For HarmonyOS NEXT, build the native executable with a Rust release that ships
the OpenHarmony target and the linker/toolchain from the HarmonyOS Native SDK.
The crate produces a normal native executable; packaging it as an HAP or HNP
(or wrapping it in an ArkTS application) is the normal platform packaging step
and is outside this repository.

The repository's CI tests Linux, macOS and Windows, checks the declared minimum
Rust version, and runs `cargo check` for representative BSD, Solaris, illumos,
OpenHarmony, Windows and non-native architecture targets. Platform quirks that
cannot be exercised by hosted CI (for example Solaris kernel limits and BSD
filesystem behavior) still receive the same generic filesystem code path.

## Development

```sh
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked --all-targets
cargo build --release --locked
```

The integration tests build temporary trees and exercise the compiled binary,
including output formats, filters, encodings, binary detection, size limits,
symlink cycles and error handling.

### Source layout

| File | Responsibility |
| --- | --- |
| `src/main.rs` | Process entry point, wire-up, output/exit handling |
| `src/cli.rs` | Argument parsing and help text |
| `src/paths.rs` | Home expansion, root validation, path display |
| `src/detection.rs` | File-name language detection |
| `src/languages.rs` | Language registry and comment grammars |
| `src/classify.rs` | Byte-level physical line classifier |
| `src/scan.rs` | Parallel traversal, file reads and aggregation |
| `src/output.rs` | Text, JSON and CSV renderers |
| `tests/cli.rs` | End-to-end tests of the compiled executable |

The repository tracks `Cargo.lock` because `loc` is an executable application.
It has no submodules and therefore no `.gitmodules`.
