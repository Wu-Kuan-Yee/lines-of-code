//! Path presentation and project-root resolution.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

fn home_directory() -> Option<OsString> {
    for variable in ["HOME", "USERPROFILE"] {
        if let Some(value) = env::var_os(variable) {
            if !value.is_empty() {
                return Some(value);
            }
        }
    }

    match (env::var_os("HOMEDRIVE"), env::var_os("HOMEPATH")) {
        (Some(drive), Some(path)) if !drive.is_empty() && !path.is_empty() => {
            let mut home = drive;
            home.push(path);
            Some(home)
        }
        _ => None,
    }
}

#[cfg(windows)]
fn strip_home_prefix(text: &str) -> Option<&str> {
    text.strip_prefix("~/").or_else(|| text.strip_prefix("~\\"))
}

#[cfg(not(windows))]
fn strip_home_prefix(text: &str) -> Option<&str> {
    text.strip_prefix("~/")
}

/// Expand a leading `~` or `~/` using the current user's home directory.
///
/// `~user` is intentionally left untouched: resolving another user's home
/// directory requires platform-specific account databases and is better left
/// to the invoking shell.
pub fn expand_tilde(input: &OsStr) -> PathBuf {
    let Some(text) = input.to_str() else {
        return PathBuf::from(input);
    };

    let rest = if text == "~" {
        Some("")
    } else {
        strip_home_prefix(text)
    };

    if let (Some(rest), Some(home)) = (rest, home_directory()) {
        let mut expanded = PathBuf::from(home);
        if !rest.is_empty() {
            expanded.push(rest);
        }
        return expanded;
    }

    PathBuf::from(input)
}

/// Render a path for reports without exposing Windows verbatim prefixes.
///
/// File access always uses the original path.  This function only affects
/// text shown to users.
pub fn display_path(path: &Path) -> String {
    let text = path.to_string_lossy();
    #[cfg(windows)]
    {
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            return format!(r"\\{rest}");
        }
        if let Some(rest) = text.strip_prefix(r"\\?\") {
            return rest.to_string();
        }
    }
    text.into_owned()
}

/// Resolve the user-supplied project directory to an existing canonical
/// directory.
pub fn resolve_root(input: &OsStr) -> Result<PathBuf, String> {
    let expanded = expand_tilde(input);
    let shown = display_path(&expanded);

    match fs::metadata(&expanded) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(format!("path is not a directory: {shown}")),
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return Err(format!("path does not exist: {shown}"));
        }
        Err(error) => return Err(format!("cannot access path {shown}: {error}")),
    }

    fs::canonicalize(&expanded).map_err(|error| format!("cannot resolve path {shown}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_unknown_tilde_forms_untouched() {
        assert_eq!(
            expand_tilde(OsStr::new("~someuser/src")),
            PathBuf::from("~someuser/src")
        );
    }

    #[cfg(not(windows))]
    #[test]
    fn does_not_treat_a_backslash_as_a_unix_home_separator() {
        assert_eq!(expand_tilde(OsStr::new("~\\src")), PathBuf::from("~\\src"));
    }

    #[test]
    fn display_is_stable_for_cross_platform_tests() {
        assert_eq!(display_path(Path::new("relative/file")), "relative/file");
    }

    #[cfg(windows)]
    #[test]
    fn strips_windows_verbatim_prefixes_from_display() {
        assert_eq!(
            display_path(Path::new(r"\\?\C:\work\project")),
            r"C:\work\project"
        );
        assert_eq!(
            display_path(Path::new(r"\\?\UNC\server\share\project")),
            r"\\server\share\project"
        );
    }
}
