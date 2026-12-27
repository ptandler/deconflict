//! Path helpers shared by the core and the CLI.
use std::env;
use std::io;
use std::path::{Path, PathBuf};

fn env_path(name: &str) -> Option<PathBuf> {
    env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// User home directory: `HOME` (Unix, MSYS) with a `USERPROFILE` fallback (Windows).
pub fn home_dir() -> Option<PathBuf> {
    env_path("HOME").or_else(|| env_path("USERPROFILE"))
}

/// Expand a leading `~/` or `~\` using [`home_dir`].
pub fn expand_tilde(path: &str) -> PathBuf {
    expand_with_home(path, home_dir().as_deref())
}

fn expand_with_home(path: &str, home: Option<&Path>) -> PathBuf {
    let rest = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\"));
    match (rest, home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(path),
    }
}

/// Canonicalize without leaking Windows' `\\?\` verbatim prefix.
pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let canonical = std::fs::canonicalize(path)?;
    Ok(strip_verbatim(canonical))
}

#[cfg(windows)]
fn strip_verbatim(path: PathBuf) -> PathBuf {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};

    let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    match strip_verbatim_wide(&wide) {
        Some(stripped) => PathBuf::from(OsString::from_wide(&stripped)),
        None => path,
    }
}

#[cfg(not(windows))]
fn strip_verbatim(path: PathBuf) -> PathBuf {
    path
}

/// Strip the verbatim prefix from a UTF-16 Windows path when it is a drive or UNC path.
#[cfg(any(windows, test))]
fn strip_verbatim_wide(wide: &[u16]) -> Option<Vec<u16>> {
    const BACKSLASH: u16 = b'\\' as u16;
    if wide.len() < 7 || wide[..4] != [BACKSLASH, BACKSLASH, b'?' as u16, BACKSLASH] {
        return None;
    }
    // \\?\UNC\server\share -> \\server\share
    let ascii =
        |unit: u16, lower: u8| unit == lower as u16 || unit == lower.to_ascii_uppercase() as u16;
    if wide.len() >= 8
        && ascii(wide[4], b'u')
        && ascii(wide[5], b'n')
        && ascii(wide[6], b'c')
        && wide[7] == BACKSLASH
    {
        let mut stripped = Vec::with_capacity(wide.len() - 6);
        stripped.extend_from_slice(&[BACKSLASH, BACKSLASH]);
        stripped.extend_from_slice(&wide[8..]);
        return Some(stripped);
    }
    // \\?\C:\... -> C:\...
    if wide[5] == b':' as u16 && wide[6] == BACKSLASH {
        return Some(wide[4..].to_vec());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_tilde_with_home() {
        let home = Path::new("/home/tester");
        assert_eq!(
            expand_with_home("~/deconflict-backups", Some(home)),
            home.join("deconflict-backups")
        );
        assert_eq!(
            expand_with_home("~\\deconflict-backups", Some(home)),
            home.join("deconflict-backups")
        );
        assert_eq!(
            expand_with_home("~/.cache/deconflict", Some(home)),
            home.join(".cache/deconflict")
        );
        assert_eq!(
            expand_with_home("/absolute/path", Some(home)),
            PathBuf::from("/absolute/path")
        );
        assert_eq!(
            expand_with_home("relative/path", Some(home)),
            PathBuf::from("relative/path")
        );
    }

    #[test]
    fn leaves_tilde_unexpanded_without_home() {
        assert_eq!(
            expand_with_home("~/deconflict-backups", None),
            PathBuf::from("~/deconflict-backups")
        );
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().collect()
    }

    fn text(wide: Vec<u16>) -> String {
        String::from_utf16(&wide).unwrap()
    }

    #[test]
    fn strips_verbatim_drive_prefix() {
        assert_eq!(
            text(strip_verbatim_wide(&wide(r"\\?\C:\Users\Jan\file.jpg")).unwrap()),
            r"C:\Users\Jan\file.jpg"
        );
    }

    #[test]
    fn strips_verbatim_unc_prefix() {
        assert_eq!(
            text(strip_verbatim_wide(&wide(r"\\?\UNC\server\share\file.jpg")).unwrap()),
            r"\\server\share\file.jpg"
        );
        assert_eq!(
            text(strip_verbatim_wide(&wide(r"\\?\unc\server\share")).unwrap()),
            r"\\server\share"
        );
    }

    #[test]
    fn keeps_non_verbatim_and_volume_prefixes() {
        assert!(strip_verbatim_wide(&wide(r"C:\Users\Jan")).is_none());
        assert!(strip_verbatim_wide(&wide(r"\\server\share\file")).is_none());
        assert!(strip_verbatim_wide(&wide(r"\\?\Volume{1234}\file")).is_none());
    }
}
