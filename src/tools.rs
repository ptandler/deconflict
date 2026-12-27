//! Optional external tool discovery, independent of any UI.

use std::collections::HashMap;
use std::env;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

const NAMES: &[&str] = &[
    "diff",
    "editor",
    "image_viewer",
    "image_editor",
    "office",
    "office_text",
    "office_compare",
    "keepass",
    "mp3_editor",
    "audio_player",
    "video_probe",
    "exiftool",
    "viewer",
    "file_manager",
];

/// Resolved tool paths. Overrides are retained verbatim without checking that they exist.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tools {
    pub found: HashMap<String, PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolMode {
    PlainTerminal,
    Tui,
    Gui,
}

impl Tools {
    pub fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&Path> {
        self.found.get(name).map(PathBuf::as_path)
    }

    pub fn available(&self, name: &str) -> bool {
        self.get(name).and_then(resolve_path).is_some()
    }

    pub fn mode(&self, name: &str) -> ToolMode {
        let executable = self
            .get(name)
            .and_then(Path::file_name)
            .map(|path| path.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let stem = [".exe", ".cmd", ".bat", ".com"]
            .iter()
            .find_map(|suffix| executable.strip_suffix(suffix))
            .unwrap_or(&executable);
        if matches!(
            stem,
            "code"
                | "code-insiders"
                | "codium"
                | "codium-insiders"
                | "diffuse"
                | "eog"
                | "explorer"
                | "gimp"
                | "gio"
                | "kate"
                | "kdiff3"
                | "kid3"
                | "kompare"
                | "libreoffice"
                | "meld"
                | "bcompare"
                | "mpv"
                | "notepad"
                | "notepad++"
                | "open"
                | "pinta"
                | "soffice"
                | "tkdiff"
                | "vlc"
                | "winmerge"
                | "winmergeu"
                | "xdg-open"
        ) {
            ToolMode::Gui
        } else if matches!(
            stem,
            "emacsclient"
                | "fresh"
                | "helix"
                | "hx"
                | "keepassxc-cli"
                | "micro"
                | "nano"
                | "nvim"
                | "vi"
                | "vim"
        ) {
            ToolMode::Tui
        } else if matches!(
            stem,
            "diff" | "exiftool" | "ffprobe" | "kid3-cli" | "odt2txt" | "pandoc"
        ) {
            ToolMode::PlainTerminal
        } else {
            match name {
                "editor" | "keepass" => ToolMode::Tui,
                "diff" | "exiftool" | "video_probe" | "office_text" => ToolMode::PlainTerminal,
                _ => ToolMode::Gui,
            }
        }
    }

    pub fn names(&self) -> &'static [&'static str] {
        NAMES
    }

    pub fn candidates(&self, name: &str) -> Vec<String> {
        candidates(name)
    }

    /// Return installed candidates in configured-first order, deduplicating aliases.
    pub fn available_candidates(&self, name: &str) -> Vec<PathBuf> {
        let mut found = Vec::new();
        if let Some(path) = self.get(name).and_then(resolve_path) {
            found.push(path);
        }
        for candidate in candidates(name) {
            let Some(path) = which(&candidate) else {
                continue;
            };
            let canonical = crate::paths::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if found.iter().all(|existing| {
                crate::paths::canonicalize(existing).unwrap_or_else(|_| existing.clone())
                    != canonical
            }) {
                found.push(path);
            }
        }
        found
    }

    pub fn hint(&self, name: &str) -> Option<&'static str> {
        hint(name)
    }

    pub fn require(&self, name: &str, action: &str) -> Result<&Path, ToolMissing> {
        self.get(name)
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| ToolMissing {
                name: name.to_owned(),
                action: action.to_owned(),
            })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolMissing {
    pub name: String,
    pub action: String,
}

impl fmt::Display for ToolMissing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} requires '{}', which was not found. Install it or set it in config.",
            self.action, self.name
        )
    }
}

impl Error for ToolMissing {}

fn candidates_with_editor(name: &str, editor: Option<&str>) -> Vec<String> {
    let values: &[&str] = match name {
        "diff" => &[
            "meld",
            "kdiff3",
            "kompare",
            "diffuse",
            "tkdiff",
            "WinMergeU.exe",
            "WinMerge.exe",
            "bcompare",
            "code",
            "code-insiders",
            "codium",
            "codium-insiders",
        ],
        "editor" => &[editor.filter(|s| !s.is_empty()).unwrap_or("vi")],
        "image_viewer" if cfg!(windows) => &["explorer.exe", "mspaint"],
        "image_viewer" if cfg!(target_os = "macos") => &["open", "qlmanage"],
        "image_viewer" => &[
            "xdg-open",
            "gio",
            "eog",
            "feh",
            "imv",
            "ristretto",
            "sxiv",
            "qview",
            "display",
        ],
        "image_editor" => &["gimp", "pinta", "kolourpaint"],
        "office" if cfg!(windows) => &["explorer.exe", "soffice", "libreoffice"],
        "office" if cfg!(target_os = "macos") => &["open", "soffice", "libreoffice"],
        "office" => &["xdg-open", "gio", "soffice", "libreoffice"],
        "office_compare" => &["soffice", "libreoffice"],
        "office_text" => &["odt2txt", "pandoc"],
        "keepass" => &["keepassxc-cli"],
        "mp3_editor" => &["kid3", "easytag", "picard", "kid3-cli"],
        "audio_player" if cfg!(windows) => &["explorer.exe", "vlc", "mpv", "ffplay"],
        "audio_player" if cfg!(target_os = "macos") => &["open", "vlc", "mpv", "ffplay"],
        "audio_player" => &[
            "xdg-open",
            "gio",
            "mpv",
            "vlc",
            "ffplay",
            "totem",
            "audacious",
            "rhythmbox",
        ],
        "video_probe" => &["ffprobe"],
        "exiftool" => &["exiftool"],
        "viewer" if cfg!(windows) => &["explorer.exe"],
        "viewer" if cfg!(target_os = "macos") => &["open"],
        "viewer" => &["xdg-open", "gio"],
        "file_manager" if cfg!(windows) => &["explorer.exe"],
        "file_manager" if cfg!(target_os = "macos") => &["open"],
        "file_manager" => &["xdg-open", "gio"],
        _ => &[name],
    };
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn resolve_path(path: &Path) -> Option<PathBuf> {
    let has_directory = path.is_absolute()
        || path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty());
    if has_directory {
        executable(path).then(|| path.to_path_buf())
    } else {
        which(&path.to_string_lossy())
    }
}

pub fn candidates(name: &str) -> Vec<String> {
    candidates_with_editor(name, env::var("EDITOR").ok().as_deref())
}

pub fn hint(name: &str) -> Option<&'static str> {
    Some(match name {
        "diff" => "meld, kdiff3, WinMerge, Beyond Compare, or VS Code",
        "editor" => "set $EDITOR, or override [tools] editor in config",
        "image_viewer" => "system default opener first, then an installed image viewer",
        "image_editor" => "gimp: apt install gimp  ·  brew install --cask gimp",
        "office" => "system default opener first; LibreOffice is detected as an alternative",
        "office_text" => "odt2txt: apt install odt2txt  ·  brew install odt2txt  ·  cand: pandoc",
        "office_compare" => "LibreOffice opens both files; use Tools > Compare Document",
        "keepass" => "keepassxc-cli: apt install keepassxc  ·  brew install keepassxc",
        "mp3_editor" => {
            "kid3/easytag: apt install kid3 easytag  ·  brew install --cask kid3 easytag"
        }
        "audio_player" => "system default opener first, then mpv, VLC, ffplay, or another player",
        "video_probe" => "ffprobe: apt install ffmpeg  ·  brew install ffmpeg",
        "exiftool" => {
            "exiftool -diff: apt install libimage-exiftool-perl  ·  brew install exiftool"
        }
        "viewer" => "xdg-open: your system default opener, no install needed",
        "file_manager" => "opens the system file manager; override [tools].file_manager if needed",
        _ => return None,
    })
}

/// Detect known roles; unknown overrides are ignored and empty overrides fall back to discovery.
pub fn detect(overrides: &HashMap<String, String>) -> Tools {
    detect_with(overrides, candidates, which)
}

fn detect_with(
    overrides: &HashMap<String, String>,
    candidates: impl Fn(&str) -> Vec<String>,
    which: impl Fn(&str) -> Option<PathBuf>,
) -> Tools {
    let mut found = HashMap::new();
    for &name in NAMES {
        let path = overrides
            .get(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                candidates(name)
                    .iter()
                    .find_map(|candidate| which(candidate))
            });
        if let Some(path) = path {
            found.insert(name.to_owned(), path);
        }
    }
    Tools { found }
}

fn executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

fn which(command: &str) -> Option<PathBuf> {
    if command.is_empty() {
        return None;
    }
    let path = Path::new(command);
    let has_directory = path.is_absolute()
        || path
            .parent()
            .is_some_and(|parent| !parent.as_os_str().is_empty());
    let dirs: Vec<PathBuf> = if has_directory {
        vec![PathBuf::new()]
    } else {
        env::var_os("PATH")
            .map(|value| env::split_paths(&value).collect())
            .unwrap_or_default()
    };
    #[cfg(windows)]
    let extensions: Vec<String> = env::var("PATHEXT")
        .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
        .split(';')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    for dir in dirs {
        let candidate = dir.join(path);
        #[cfg(windows)]
        {
            if extensions
                .iter()
                .any(|ext| command.to_uppercase().ends_with(&ext.to_uppercase()))
                && executable(&candidate)
            {
                return Some(candidate);
            }
            for ext in &extensions {
                let mut extended = candidate.as_os_str().to_os_string();
                extended.push(ext);
                let extended = PathBuf::from(extended);
                if executable(&extended) {
                    return Some(extended);
                }
            }
        }
        #[cfg(not(windows))]
        if executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovery_respects_order_overrides_and_missing_tools() {
        let overrides = HashMap::from([
            ("diff".into(), "not-validated".into()),
            ("office".into(), "".into()),
            ("unknown".into(), "ignored".into()),
        ]);
        let tools = detect_with(
            &overrides,
            |name| candidates_with_editor(name, None),
            |candidate| match candidate {
                "meld" | "soffice" | "libreoffice" => {
                    Some(PathBuf::from(format!("/bin/{candidate}")))
                }
                _ => None,
            },
        );
        assert_eq!(tools.get("diff"), Some(Path::new("not-validated")));
        assert_eq!(tools.get("office"), Some(Path::new("/bin/soffice")));
        assert_eq!(tools.get("unknown"), None);
        assert_eq!(tools.get("video_probe"), None);
        assert!(!tools.is_empty());
    }

    #[test]
    fn metadata_and_errors_match_python() {
        let tools = Tools::default();
        assert!(tools.is_empty());
        assert_eq!(tools.names().len(), 14);
        assert!(tools.names().iter().all(|name| tools.hint(name).is_some()));
        assert_eq!(tools.hint("unknown"), None);
        assert_eq!(tools.candidates("custom"), ["custom"]);
        assert_eq!(candidates_with_editor("editor", None), ["vi"]);
        assert_eq!(candidates_with_editor("editor", Some("")), ["vi"]);
        assert_eq!(
            candidates_with_editor("editor", Some("my editor")),
            ["my editor"]
        );
        let error = tools.require("diff", "Compare").unwrap_err();
        assert_eq!(error.name, "diff");
        assert_eq!(
            error.to_string(),
            "Compare requires 'diff', which was not found. Install it or set it in config."
        );
    }

    #[test]
    fn file_manager_candidates_use_the_platform_opener() {
        let candidates = candidates("file_manager");
        assert!(!candidates.is_empty());
        #[cfg(windows)]
        assert_eq!(candidates, ["explorer.exe"]);
        #[cfg(target_os = "macos")]
        assert_eq!(candidates, ["open"]);
        #[cfg(not(any(windows, target_os = "macos")))]
        assert_eq!(candidates, ["xdg-open", "gio"]);
    }

    #[test]
    fn default_view_candidates_use_the_system_opener_first() {
        #[cfg(windows)]
        let expected = "explorer.exe";
        #[cfg(target_os = "macos")]
        let expected = "open";
        #[cfg(not(any(windows, target_os = "macos")))]
        let expected = "xdg-open";

        assert_eq!(candidates("audio_player").first().unwrap(), expected);
        assert_eq!(candidates("image_viewer").first().unwrap(), expected);
        assert_eq!(candidates("office").first().unwrap(), expected);
    }

    #[test]
    fn available_alternatives_keep_the_configured_tool_first() {
        let configured = env::current_exe().unwrap();
        let tools = Tools {
            found: HashMap::from([("diff".into(), configured.clone())]),
        };
        assert_eq!(
            tools.available_candidates("diff").first(),
            Some(&configured)
        );
    }

    #[test]
    fn availability_and_modes_classify_external_tools() {
        let tools = Tools {
            found: HashMap::from([
                ("editor".into(), PathBuf::from("/custom/fresh")),
                ("diff".into(), PathBuf::from("/custom/meld")),
                ("exiftool".into(), PathBuf::from("/custom/exiftool")),
                ("image_viewer".into(), PathBuf::from("/custom/viewer")),
            ]),
        };
        assert_eq!(tools.mode("editor"), ToolMode::Tui);
        assert_eq!(tools.mode("diff"), ToolMode::Gui);
        assert_eq!(tools.mode("exiftool"), ToolMode::PlainTerminal);
        assert_eq!(tools.mode("image_viewer"), ToolMode::Gui);
        assert!(!tools.available("diff"));
    }

    #[test]
    fn which_accepts_real_executable_and_rejects_missing_or_directory() {
        let executable = env::current_exe().unwrap();
        assert_eq!(which(executable.to_str().unwrap()), Some(executable));
        assert_eq!(which(""), None);
        assert_eq!(which("."), None);
        assert_eq!(which("/definitely-missing-deconflict-tool"), None);
        let tools = Tools {
            found: HashMap::from([("editor".into(), env::current_exe().unwrap())]),
        };
        assert!(tools.available("editor"));
    }
}
