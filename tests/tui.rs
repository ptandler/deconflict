//! PTY-level contracts for the full-screen TUI.

use console::strip_ansi_codes;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::{
    fs,
    io::{Read, Write},
    num::NonZeroU16,
    path::{Path, PathBuf},
    sync::{mpsc, Mutex, MutexGuard, OnceLock},
    thread,
    time::{Duration, Instant, SystemTime},
};
use tempfile::TempDir;
use vt100::Parser;

fn serial() -> MutexGuard<'static, ()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|error| error.into_inner())
}

struct Fixture {
    temp: TempDir,
    root: PathBuf,
    config: PathBuf,
    cache: PathBuf,
    backup: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("files");
        fs::create_dir_all(&root).expect("root dir");
        let base = root.join("note.txt");
        let copy = root.join("note (conflicted copy 2026-01-01).txt");
        fs::write(&base, "shared\nbase\n").expect("base");
        fs::write(&copy, "shared\ncopy with extra content\n").expect("copy");
        let older = SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000);
        fs::File::options()
            .write(true)
            .open(&base)
            .and_then(|file| file.set_modified(older))
            .expect("set base mtime");
        fs::File::options()
            .write(true)
            .open(&copy)
            .and_then(|file| file.set_modified(older + Duration::from_secs(3600)))
            .expect("set copy mtime");
        let config = temp.path().join("config.toml");
        let cache = temp.path().join("cache");
        let backup = temp.path().join("backups");
        let toml_path = |path: &Path| path.display().to_string().replace('\\', "/");
        fs::write(
            &config,
            format!(
                "[general]\ncache_dir = \"{}\"\nbackup_dir = \"{}\"\n",
                toml_path(&cache),
                toml_path(&backup)
            ),
        )
        .expect("config");
        Self {
            temp,
            root,
            config,
            cache,
            backup,
        }
    }

    fn empty() -> Self {
        let fixture = Self::new();
        fs::remove_file(fixture.root.join("note (conflicted copy 2026-01-01).txt"))
            .expect("remove conflict");
        fixture
    }

    fn three() -> Self {
        let fixture = Self::new();
        fs::write(
            fixture.root.join("note (conflicted copy 2026-01-02).txt"),
            "shared\nbase\nsecond copy\n",
        )
        .expect("second conflict");
        fixture
    }

    fn with_diff_tool() -> Self {
        let fixture = Self::new();
        let exe = std::env::current_exe()
            .expect("current exe")
            .display()
            .to_string()
            .replace('\\', "/");
        let mut config = fs::read_to_string(&fixture.config).expect("config");
        config.push_str(&format!("\n[tools]\ndiff = \"{exe}\"\n"));
        fs::write(&fixture.config, config).expect("rewrite config");
        fixture
    }

    fn with_images() -> Self {
        let fixture = Self::empty();
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-files/img");
        for entry in fs::read_dir(source).expect("sample images") {
            let source = entry.expect("sample image").path();
            if source.is_file() {
                let name = source.file_name().expect("sample image name");
                fs::copy(&source, fixture.root.join(name)).expect("copy sample image");
            }
        }
        fixture
    }

    fn large() -> Self {
        let fixture = Self::new();
        for index in 0..4000 {
            fs::write(
                fixture.root.join(format!("filler-{index:05}.txt")),
                format!("filler {index}\n"),
            )
            .expect("filler file");
        }
        fixture
    }

    fn command_args(&self) -> Vec<String> {
        vec![
            "resolve".into(),
            "--tui".into(),
            "--config".into(),
            self.config.display().to_string(),
            "--no-cache".into(),
            self.root.display().to_string(),
        ]
    }

    fn bare_command_args(&self) -> Vec<String> {
        vec![
            "--config".into(),
            self.config.display().to_string(),
            "--tui-if-conflicts".into(),
            self.root.display().to_string(),
        ]
    }

    fn contents_unchanged(&self) {
        assert_eq!(
            fs::read_to_string(self.root.join("note.txt")).expect("base"),
            "shared\nbase\n"
        );
        assert!(self
            .root
            .join("note (conflicted copy 2026-01-01).txt")
            .exists());
    }
}

fn contains_text(output: &str, needle: &str) -> bool {
    let compact = |value: &str| -> String {
        value
            .chars()
            .filter(|character| !character.is_whitespace())
            .collect()
    };
    compact(output).contains(&compact(needle))
}

fn run_pty(args: &[String], keys: &[u8], expected: &[&str]) -> String {
    run_pty_stages(args, &[(expected, keys)])
}

struct PtyOutput {
    bytes: Vec<u8>,
    screens: Vec<String>,
    success: bool,
}

fn run_pty_capture(
    args: &[String],
    stages: &[(&[&str], &[u8])],
    env_vars: &[(&str, &str)],
) -> PtyOutput {
    let pty = native_pty_system();
    let pair = pty
        .openpty(PtySize {
            rows: 32,
            cols: 120,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("openpty");
    let mut command = CommandBuilder::new(env!("CARGO_BIN_EXE_deconflict"));
    command.args(args);
    command.env("TERM", "xterm-256color");
    command.env("NO_COLOR", "1");
    for (key, value) in env_vars {
        command.env(*key, *value);
    }
    let mut child = pair.slave.spawn_command(command).expect("spawn TUI");
    drop(pair.slave);

    let mut reader = pair.master.try_clone_reader().expect("pty reader");
    let (output_tx, output_rx) = mpsc::channel::<Vec<u8>>();
    thread::spawn(move || {
        let mut buffer = [0u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) | Err(_) => break,
                Ok(count) => {
                    if output_tx.send(buffer[..count].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    let rows = NonZeroU16::new(32).expect("rows");
    let cols = NonZeroU16::new(120).expect("cols");
    let mut screen = Parser::new(rows, cols, 0);
    let mut writer = pair.master.take_writer().expect("pty writer");
    let mut bytes = Vec::new();
    let mut screens = Vec::new();
    let mut seen = String::new();
    for (expected, keys) in stages {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            while let Ok(chunk) = output_rx.try_recv() {
                screen.process(&chunk);
                bytes.extend(chunk);
            }
            let current = screen.screen().contents();
            let bytes_lossy = String::from_utf8_lossy(&bytes);
            let emitted = strip_ansi_codes(&bytes_lossy);
            let observed = format!("{seen}\n{current}\n{emitted}");
            if expected
                .iter()
                .all(|needle| contains_text(&observed, needle))
            {
                seen.push_str(&current);
                seen.push('\n');
                screens.push(current);
                break;
            }
            if Instant::now() >= deadline {
                let plain = strip_ansi_codes(&String::from_utf8_lossy(&bytes)).into_owned();
                panic!("TUI did not show {expected:?}; screen:\n{current}\nraw output:\n{plain}");
            }
            thread::sleep(Duration::from_millis(50));
        }
        writer.write_all(keys).expect("send keys");
    }

    let (status_tx, status_rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = status_tx.send(child.wait());
    });
    let status = status_rx
        .recv_timeout(Duration::from_secs(15))
        .expect("TUI did not exit after keys")
        .expect("wait");
    drop(writer);
    while let Ok(chunk) = output_rx.recv_timeout(Duration::from_millis(200)) {
        screen.process(&chunk);
        bytes.extend(chunk);
    }
    screens.push(screen.screen().contents());
    PtyOutput {
        bytes,
        screens,
        success: status.success(),
    }
}

fn run_pty_raw(args: &[String], stages: &[(&[&str], &[u8])], env_vars: &[(&str, &str)]) -> Vec<u8> {
    let run = run_pty_capture(args, stages, env_vars);
    assert!(run.success, "TUI command exited unsuccessfully");
    run.bytes
}

fn run_pty_stages(args: &[String], stages: &[(&[&str], &[u8])]) -> String {
    run_pty_stages_env(args, stages, &[])
}

fn run_pty_stages_env(
    args: &[String],
    stages: &[(&[&str], &[u8])],
    env_vars: &[(&str, &str)],
) -> String {
    let run = run_pty_capture(args, stages, env_vars);
    assert!(run.success, "TUI command exited unsuccessfully");
    let mut output = run.screens.join("\n");
    output.push('\n');
    output.push_str(&strip_ansi_codes(&String::from_utf8_lossy(&run.bytes)));
    output
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_renders_conflicts_and_quits_when_scan_is_done_in_dry_run() {
    let _serial = serial();
    let fixture = Fixture::new();
    let mut args = fixture.command_args();
    args.push("--dry-run".into());
    run_pty(
        &args,
        b"Q",
        &[
            "conflicts:1",
            "note.txt",
            "keep base",
            "dry-run",
            "(q) quit",
            "field",
            "#0note",
        ],
    );

    fixture.contents_unchanged();
    assert!(!fixture.backup.exists());
    assert!(!fixture.cache.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_exits_after_all_conflicts_are_skipped() {
    let _serial = serial();
    let fixture = Fixture::new();
    let mut args = fixture.command_args();
    args.push("--dry-run".into());
    let output = run_pty(&args, b"s", &["conflicts:1", "(s) skip"]);

    assert!(
        contains_text(&output, "dry-run complete: 0 conflicts resolved, 1 skipped"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    assert!(!fixture.backup.exists());
    assert!(!fixture.cache.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_records_skip_before_applying() {
    let _serial = serial();
    let fixture = Fixture::new();
    let mut args = fixture.command_args();
    args.push("--dry-run".into());
    let output = run_pty(&args, b"sQ", &["conflicts:1", "(s) skip", "(q) quit"]);
    assert!(contains_text(&output, "1 skipped"), "output:\n{output}");
    fixture.contents_unchanged();
    assert!(!fixture.backup.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_applies_recorded_keep_base_in_real_run() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty(
        &fixture.command_args(),
        b"0",
        &["conflicts:1", "(0) keep base", "(q) quit"],
    );
    assert!(
        contains_text(&output, "resolved 1 conflict"),
        "output:\n{output}"
    );
    assert_eq!(
        fs::read_to_string(fixture.root.join("note.txt")).expect("base"),
        "shared\nbase\n"
    );
    assert!(!fixture
        .root
        .join("note (conflicted copy 2026-01-01).txt")
        .exists());
    assert!(fs::read_dir(&fixture.backup)
        .expect("backup dir")
        .next()
        .is_some());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn quit_cancels_without_writes() {
    let _serial = serial();
    let fixture = Fixture::large();
    let output = run_pty(&fixture.command_args(), b"q", &["deconflict", "(q) quit"]);
    assert!(contains_text(&output, "quit"), "output:\n{output}");
    fixture.contents_unchanged();
    assert!(!fixture.backup.exists());
    assert!(!fixture.cache.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn ctrl_c_exits_tui() {
    let _serial = serial();
    let fixture = Fixture::new();
    let mut args = fixture.command_args();
    args.push("--dry-run".into());
    let output = run_pty(&args, b"\x03", &["conflicts:1", "keep base"]);
    assert!(
        contains_text(&output, "interrupt") || contains_text(&output, "quit"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_without_conflicts_starts_on_log_tab_and_offers_quit() {
    let _serial = serial();
    let fixture = Fixture::empty();
    let output = run_pty(
        &fixture.command_args(),
        b"q",
        &["no conflicts found", "(q) quit", " log "],
    );
    assert!(
        contains_text(&output, "ready")
            && contains_text(&output, "0 decided")
            && contains_text(&output, "log help")
            && !contains_text(&output, "metafilesdiff"),
        "output:\n{output}"
    );
    assert!(!fixture.backup.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_if_conflicts_skips_tui_for_empty_bare_scan() {
    let _serial = serial();
    let fixture = Fixture::empty();
    let bytes = run_pty_raw(&fixture.bare_command_args(), &[], &[]);
    let output = String::from_utf8_lossy(&bytes);
    assert!(
        contains_text(&output, "no conflicts found"),
        "output:\n{}",
        strip_ansi_codes(&output)
    );
    assert!(
        !output.contains("\u{1b}[?1049h"),
        "empty scan unexpectedly entered the alternate screen"
    );
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_if_conflicts_reports_empty_incomplete_scan_without_tui() {
    let _serial = serial();
    let fixture = Fixture::empty();
    let mut args = fixture.bare_command_args();
    args.pop();
    args.push(fixture.root.join("missing").display().to_string());

    let run = run_pty_capture(&args, &[], &[]);
    let output = String::from_utf8_lossy(&run.bytes);
    assert!(!run.success, "incomplete scan unexpectedly succeeded");
    assert!(
        contains_text(&output, "scan incomplete; refusing to resolve"),
        "output:\n{}",
        strip_ansi_codes(&output)
    );
    assert!(
        !output.contains("\u{1b}[?1049h"),
        "empty incomplete scan unexpectedly entered the alternate screen"
    );
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_if_conflicts_starts_tui_when_bare_scan_finds_conflicts() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty(
        &fixture.bare_command_args(),
        b"q",
        &["conflicts:1", "(q) quit"],
    );
    assert!(contains_text(&output, "keep base"), "output:\n{output}");
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_h_opens_keyboard_shortcuts() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"h"),
            (&["keyboard shortcuts", "Left/Right"], b"\x03"),
        ],
    );
    assert!(
        contains_text(&output, "press (h) to list keyboard shortcuts"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_question_mark_lists_commands() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"?"),
            (&["tools/config", "built-in", "(q) quit"], b"\x03"),
        ],
    );
    assert!(
        contains_text(&output, "file type: text"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_question_mark_lists_executable_commands() {
    let _serial = serial();
    let fixture = Fixture::with_diff_tool();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"?"),
            (&["file type: text", "PlainTerminal"], b"\x03"),
        ],
    );
    assert!(
        contains_text(&output, "file type: text") && contains_text(&output, "PlainTerminal"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_group_list_shows_file_count() {
    let _serial = serial();
    let fixture = Fixture::three();
    let output = run_pty(
        &fixture.command_args(),
        b"q",
        &["note.txt(3x)", "nextcloud"],
    );
    assert!(contains_text(&output, "note.txt (3x)"), "output:\n{output}");
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_diff_uses_selected_file() {
    let _serial = serial();
    let fixture = Fixture::three();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"\t"),
            (&["content:base"], b"\x1b[B\x1b[B"),
            (&["size:↑12B"], b"d"),
            (&["--- ", "+++ ", "second copy"], b"\x03"),
        ],
    );
    assert!(
        contains_text(&output, "+second copy")
            && !contains_text(&output, "+copy with extra content"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_files_tab_shows_selected_file_relations() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"m"),
            (&["field", "#0note", "modified"], b"\t"),
            (
                &["content:base", "selectacopytocomparewith#0", "(↑19B)"],
                b"\x1b[B",
            ),
            (
                &["copywithextracontent", "differs", "size:↑19B", "findings:"],
                b"\x03",
            ),
        ],
    );
    assert!(
        contains_text(&output, "selectacopytocomparewith#0"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_titles_selected_conflict_and_shows_full_filename() {
    let _serial = serial();
    let fixture = Fixture::new();
    let old_copy = fixture.root.join("note (conflicted copy 2026-01-01).txt");
    let copy_name = "note (conflicted copy 2026-01-01 123456).txt";
    fs::rename(old_copy, fixture.root.join(copy_name)).expect("rename conflict");
    let main_expected = ["main - /", "(b) keep both"];
    let files_expected = ["files - /", "123456).txt"];
    let detail_expected = ["filename: note (conflicted copy 2026-01-01 123456).txt"];
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&main_expected, b"\t"),
            (&files_expected, b"\x1b[B"),
            (&detail_expected, b"\x03"),
        ],
    );
    assert!(
        contains_text(
            &output,
            "filename: note (conflicted copy 2026-01-01 123456).txt"
        ),
        "output:\n{output}"
    );
    assert_eq!(
        fs::read_to_string(fixture.root.join("note.txt")).expect("base"),
        "shared\nbase\n"
    );
    assert!(fixture.root.join(copy_name).exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_arrow_keys_switch_tabs() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"\x1b[C"),
            (&["content:base"], b"\x1b[D"),
            (&["field", "#0note", "modified"], b"\x03"),
        ],
    );
    assert!(
        contains_text(&output, "content:base") && contains_text(&output, "#0note"),
        "output:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_file_detail_shows_analysis_findings() {
    let _serial = serial();
    let fixture = Fixture::new();
    let copy = fixture.root.join("note (conflicted copy 2026-01-01).txt");
    fs::write(&copy, "shared\nbase\nextra note\n").expect("rewrite copy");
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["(b) keep both", "(q) quit"], b"m"),
            (&["field", "#0note"], b"\t"),
            (&["selectacopytocomparewith#0"], b"\x1b[B"),
            (&["findings:"], b"\x1b[6;2~"),
            (&["recommended"], b"\x03"),
        ],
    );
    assert!(contains_text(&output, "findings:"), "output:\n{output}");
    assert_eq!(
        fs::read_to_string(fixture.root.join("note.txt")).expect("base"),
        "shared\nbase\n"
    );
    assert!(copy.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_tool_launch_switches_to_details() {
    let _serial = serial();
    let fixture = Fixture::with_diff_tool();
    let output = run_pty_stages(
        &fixture.command_args(),
        &[
            (&["conflicts:1", "(b) keep both"], b"m\t"),
            (&["(x) external diff"], b"x"),
            (
                &[
                    " details ",
                    "launching: external diff",
                    "finished: exit status: 0",
                ],
                b"\x03",
            ),
        ],
    );
    assert!(
        contains_text(&output, "launching: external diff"),
        "no launch feedback:\n{output}"
    );
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn kitty_acks_do_not_record_keep_copy_decisions() {
    let _serial = serial();
    let fixture = Fixture::with_images();
    let mut args = fixture.command_args();
    args.push("--dry-run".into());
    let output = run_pty_stages_env(
        &args,
        &[
            (&["conflicts:1", "(b) keep both"], b"m\t"),
            (&["(i) images"], b"i"),
            (
                &["kitty inline images are drawn"],
                b"\x1b_Gi=1,p=1;OK\x1b\\\x1b_Gi=2,p=1;OK\x1b\\q",
            ),
        ],
        &[("KITTY_WINDOW_ID", "1")],
    );
    assert!(
        !contains_text(&output, "recorded: keep copy"),
        "phantom decisions in output:\n{output}"
    );
    assert!(
        contains_text(&output, "0 decided"),
        "unexpected decided count:\n{output}"
    );
    assert!(!fixture.backup.exists());
    drop(fixture.temp);
}

#[test]
#[cfg_attr(
    windows,
    ignore = "Windows ConPTY produces no PTY output in this harness"
)]
fn tui_copies_log_with_osc52() {
    let _serial = serial();
    let fixture = Fixture::new();
    let bytes = run_pty_raw(
        &fixture.command_args(),
        &[
            (&["conflicts:1", "(q) quit"], b"\x1b[C\x1b[C\x1b[C"),
            (&["log", "copy tab"], b"y"),
            (&["clipboard escape sent"], b"q"),
        ],
        &[],
    );
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("\x1b]52;c;"), "no OSC 52 sequence in output");
    fixture.contents_unchanged();
    drop(fixture.temp);
}

#[test]
fn tui_requires_a_terminal() {
    let _serial = serial();
    let fixture = Fixture::new();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_deconflict"))
        .args(["resolve", "--tui", "--config"])
        .arg(&fixture.config)
        .arg(&fixture.root)
        .output()
        .expect("run non-TTY TUI");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("requires an interactive terminal"),
        "{stderr}"
    );
}
