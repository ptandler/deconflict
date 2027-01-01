---
sessionId: session-261124-083002-tf9r
---

# Goals

### Direction
A complete Rust replacement, including a Rust TUI, is feasible and a good learning project. Prioritize reliability, then speed, while preserving or improving UX. Deliver incrementally with behavioral parity; preserve existing commands and outcomes rather than exact visual formatting. Benchmarking is supporting evidence, not a primary goal; avoid assuming speed gains.

### Compatibility and safety
Preserve conflict patterns and custom configuration, CLI and interactive workflows, media metadata and external tools, cache and decision-log behavior, and backup-first resolution. Keep user data safe, including on failures; dry-run must not write anywhere. Record existing discrepancies as explicit compatibility decisions rather than silently reproducing bugs.

### Scope
Implement the migration in the delivery order below. Work in `rust/`; the Python implementation is a frozen, read-only reference until parity is established — do not modify Python sources or tests, and do not modify sample data. Do not create a branch unless requested.

# Technical Design

### Existing baseline
`scan.py` walks roots serially and groups sorted paths; `engine.py` coordinates cache, analysis and resolution; `analyze.py` hashes and compares files; `resolve.py` backs up losers and logs decisions. `cli.py` and `tui/app.py` are separate frontends; `media.py`, `patterns.py`, `config.py`, and `launchers.py` contain substantial compatibility requirements. The referenced `.opencode/plans/2026-08-30-deconflict.md` is absent in this checkout.

### Rust architecture
Build a UI-free core with explicit discovery, grouping, analysis, cache, resolution and tool-launching boundaries, plus CLI and TUI frontends. Consider `clap` for CLI and `ratatui` with `crossterm` for TUI; validate dependency and platform fit before committing. Keep existing TOML and JSONL formats compatible, including regex features supported by existing custom patterns; investigate Python/Rust regex differences rather than assuming equivalence.

Ship the core as a Rust library consumed by a separate Rust CLI. Support the custom regex features needed in practice rather than blocking on complete Python regex parity; test Windows later. CLI progress should distinguish provisional findings from final results, keep machine-readable output usable, and never permit resolution after an incomplete scan.

Discovery feeds an in-memory coordinator; grouping and provisional analysis overlap further discovery. Use one shared worker pool for directory and analysis tasks, favoring analysis with fairness so discovery cannot starve. Finalize groups only once all relevant discovery is complete, including overlapping roots and symlink handling; provisional UI results cannot authorize destructive operations. Revalidate file identity and metadata before resolution, and serialize mutations and decision logging.

Expose documented configuration and CLI overrides for worker count, with conservative defaults and a one-worker mode. Respect existing `nice`/`ionice` inheritance on Linux; document external usage and portability rather than promising platform-independent I/O priority. Resource limits do not guarantee low CPU, memory, or disk impact; evaluate optional throttling only against measured need.

### Scheduling decision
Keep all pending directory and analysis tasks in memory without queue capacity limits; prioritize execution rather than delaying discovery to limit backlog. Do not reopen and rescan directories to control memory. Limit concurrent workers and open directory handles; memory grows with the number of tasks and results, assumed manageable for intended workloads. Measure performance rather than assuming an ideal priority policy.

```mermaid
graph LR
Roots --> Discovery
Discovery --> Coordinator
Coordinator --> Pool
Pool --> Discovery
Pool --> Analysis
Analysis --> Coordinator
Coordinator --> CLI
Coordinator --> TUI
CLI --> Resolver
TUI --> Resolver
Resolver --> BackupLog
```

### Risks
Filesystem changes during scanning, missing files, duplicate roots, ordering, case sensitivity, symlinks, errors and cache invalidation require explicit semantics. Maintain deterministic final ordering despite concurrency. Media parity, terminal behavior and Windows support may be harder than the core port. The current `Engine.scan()` refreshes cache even when dry-run is configured; verify and document this discrepancy against the stated no-write requirement.

# Validation

### Shared executable contract
Extend the existing `pytest` infrastructure with subprocess-based black-box tests parameterized by executable command: run against Python first, then the Rust binary. Use isolated temporary homes, config, cache, backup directories and copied fixtures; normalize paths and nondeterministic timestamps, while asserting exit codes, meaningful output and filesystem/log effects. Keep existing Typer-specific unit tests separately. Use PTY-based tests for representative interactive CLI/TUI flows; subprocess tests alone cannot establish TUI parity.

### Coverage and performance
Cover patterns/custom regex, grouping, multiple copies, missing bases, config, auto rules, dry-run no-write guarantees, backup/restore safety, decision logs, media/tool fallbacks and errors. Test one and multiple workers, randomized completion order, cancellation, overlapping roots, symlinks, permissions and files changing mid-scan. Use reproducible benchmarks when useful to assess performance, documenting workload and limitations; avoid hard speed claims or brittle CI timing thresholds.

# Delivery Steps

### ✓ Step 1: Establish behavioral and performance baselines
The Python implementation has an executable-level compatibility baseline.
- Inventory CLI, TUI, configuration, media, safety and platform behavior using existing tests and documentation.
- Add isolated subprocess-based `pytest` contract cases for Python, including dry-run and backup/log effects; record discrepancies without silently changing requirements.
- Define reproducible benchmark datasets and collect baseline measurements.

### ✓ Step 2: Build streaming Rust core
A UI-free Rust core discovers, groups and compares conflicts with bounded concurrency.
- Port patterns, configuration, traversal, grouping, hashing and analysis from the corresponding Python modules.
- Implement the shared fair scheduler, in-memory queues, provisional results and final grouping barrier with worker controls.
- Test deterministic output, concurrency limits, filesystem races and existing custom-pattern compatibility; use benchmarks where useful.

Status: 48 Rust tests pass; cancellation and disappearing-base errors are covered. ASCII regex support remains partial, Windows behavior unverified, and filesystem snapshots are not atomic. Media and mutation-time revalidation are deferred to step 3.

### ! Step 3: Port safe resolution and integrations — complete for core parity
The Rust core preserves resolution, cache and external-tool behavior safely.
- Port backup-first actions, dry-run, JSONL logging, cache, media metadata and tool discovery with compatible formats.
- Revalidate before changes and serialize filesystem mutations; handle cross-device moves and failures safely.
- Extend contract and fault-path tests against both executables.

Status: 61 Rust library tests pass. The 61-test library suite is green after the current cache/media API changes. Cancellation and disappearing-base errors are covered. ASCII regex support remains partial, Windows behavior unverified, and filesystem snapshots are not atomic. Media and cache APIs are implemented, but final CLI behavior and executable contracts still need validation.

**Current progress:**
- `resolve.rs` is exported as `deconflict_core::resolve`.
- Resolver unit and integration coverage includes dry-run, backup/log behavior, partial failures, symlinks, missing-scan rejection and changed-file rejection.
- Cache JSON loading, saving, keying, cleaning and dry-run protection are implemented in `cache.rs`.
- Added cache-aware and media-aware Rust group-analysis entry points in `analysis.rs`.
- `media.rs` now has a translated tool structure and content/metadata extraction APIs available to group analysis.
- Rust CLI scan/resolve code now passes cache and media configuration into analysis; `--no-cache` and `--refresh` surfaces are present.
- The release executable build started; shared executable-contract validation was not completed before stopping for today.

**Remaining Step 3 work:**
1. Validate cache reuse, refresh, no-cache and dry-run behavior against existing JSON/cache fixtures and executable contracts.
2. Correct/cache-test any media fields, kind detection or recommendation regressions found by contracts.
3. Persist/invalidate scan cache according to real resolve and dry-run semantics only after successful validation.
4. Close cross-device, recovery and interprocess-race gaps with fault-path tests.
5. Preserve JSONL and backup formats explicitly, documenting intentional compatibility decisions.

**CLI milestone completed:**
- Added a `clap`-based Rust executable named `deconflict` with `version`, `patterns`, `scan`, `resolve`, `init-config`, `setup`, `config` and `cache clean` surfaces.
- `scan`, `resolve --dry-run`, real resolution and backup decisions previously passed shared executable contracts.
- Fixed CLI pattern-name output and Python-compatible backup subdirectories/filenames.

**Verified next-step sequence:**
1. Finish cache/media wiring and run Rust plus shared executable contracts.
2. Close interprocess-race, cross-device and recovery gaps, then add executable-level resolution contracts.
3. Add real progress and bare interactive behavior, then the Ratatui TUI and PTY coverage.
4. Keep Python as the reference until Rust contracts pass; do not switch packaging or require Rust for existing users.

### ✓ Step 4: Finish CLI parity

**CLI parity status:**
- Restored the Rust CLI build and implemented setup/config/cache handlers.
- Root `--version`, root/bare command parsing, and scan/resolve option surfaces compile.
- Cache/media analysis entry points compile with the Rust library suite.
- `--no-cache` and `--refresh` are wired and have executable contract coverage.
- Real scan progress and a skipable bare CLI fallback are implemented.
- Rust interactive resolve reports per-group metadata, text differences, consideration notes and recommendations, then accepts the recommendation on Enter or base/copy/keep-both/skip/quit actions.
- Generic Rust metadata reports format created and modified timestamps separately, using Unix change time as the creation-time fallback.
- ExifTool metadata is parsed from JSON so MP3 fields and ID3 tags render with their real names and values. Tables highlight differences, newer/larger values, and recommendations with terminal-aware styling that is disabled for piped output or `NO_COLOR`.
- `--auto` remains noninteractive; `--tui` launches the Rust TUI described in Step 5.
- A copied `sample-files/` fixture smoke test found 9 conflict groups successfully.

**CLI completion sequence:**
1. ✓ Finish cache/media wiring and shared Python-vs-Rust executable contracts.
2. ✓ Fix contract failures and close executable-level resolution, dry-run and backup/log gaps.
3. ✓ Implement real CLI progress and bare interactive behavior; validate PTY flows where practical.
4. ✓ Run the full Rust suite, shared contracts and benchmark smoke checks.
5. ✓ Add CLI analysis-report parity and its executable contracts; commit the CLI milestone before further TUI work.

**Stable CLI gate:**
- A release build starts successfully on the target machine.
- Cache, refresh, no-cache and dry-run contracts pass for Python and Rust.
- Resolution, backup, JSONL and failure/recovery contracts pass.
- Existing CLI commands retain compatible options, exit codes and meaningful output.
- CLI resolution reports file metadata, content differences, considerations, recommendations, and interactive choices consistently with the Python CLI.
- Bare CLI behavior is usable; TTY invocation launches the Rust TUI, and `--no-tui` keeps the CLI fallback.
- The Rust test suite is green; frozen Python `mise run check` failures are tracked in Step 5.

**Current milestone — CLI report parity and Rust TUI implemented:**
- `main.rs` now only parses arguments and starts dispatch. CLI definitions, config helpers, progress, bare interactive mode, and scan/resolve commands live in focused modules.
- Successful scans save the file count in an optional `.count` sidecar; later scans reuse it as a progress estimate. `--no-cache`, dry-run resolution, and incomplete scans do not write estimates. Cache invalidation removes the sidecar.
- Progress labels distinguish files seen, the previous-run file estimate, directory entries discovered, and conflict copies queued/analyzed. ETA and overlapping discovery/analysis time windows are shown.
- Interactive progress uses two rows: timings and counters first, current path second; counts are compacted on narrower terminals. Unit tests cover the layout.
- `.github/instructions/rust.instructions.md` records Rust module boundaries, UI-free core rules, cache safety, test layout and quality gates.
- Architecture review: separate scan and resolve command modules add value because both implementations have distinct cache/progress/resolution workflows; keep the small remaining command handlers together.
- The Rust analysis core and CLI presentation are implemented; interactive reports include metadata, content differences, considerations, recommendations and actions. ExifTool JSON fields are preserved and styled tables honor terminal color support.
- Validation passed: Rust tests, Clippy with warnings denied, release build, shared executable contracts (7 passed, 1 skipped), and a copied `sample-files/` smoke scan (9 conflict groups).

**Follow-up complete:** restored full ExifTool metadata in Rust reports and added terminal-aware styling.

**Streaming interactive CLI — complete:**
- Directory-ready events now emit only after traversal and conflict-copy snapshots finish; failed/incomplete directories do not publish usable groups.
- Rich group analysis runs in a background worker while scanning continues. The CLI displays each analyzed group as soon as it is ready, with status updates while waiting for subsequent results.
- `resolve --wait-for-scan` delays interaction until discovery ends; `resolve --wait-for-analysis` waits for both discovery and all group reports. These flags are mutually exclusive and unavailable with `--auto`.
- User decisions are buffered until scanning and all group analyses succeed; an incomplete scan cannot mutate files, including choices already entered.
- Verified with Rust formatting, tests, Clippy, release build, and the Rust executable contract suite.

**Streaming CLI follow-up — complete:** progress redraws suspend while reports and prompts are displayed; “Choice recorded” and scan/analysis wait messages appear only when results are actually pending, and identical statuses are not repeated. On `q`, finish outstanding scan work quietly so prior choices remain eligible and the successful-scan estimate can still be saved. Validated by Rust unit/integration tests, Clippy, and a pseudo-terminal prompt/progress smoke test.

**Quit behavior — implemented:**
- `q` quits interaction but lets an active scan finish, preserving already recorded choices.
- `Q` cancels active scanning and queued group analysis, discards buffered choices, and does not persist a successful-scan estimate.
- Validated prompt case distinction, cancellation state, and executable behavior (no resolution or estimate on `Q`).

**Action milestone — complete in Rust:**
- Kept Python files and behavior unchanged; used the Python action matrix as a compatibility reference.
- Added UI-free action descriptors, per-kind availability, command construction, tool-mode classification, and text diff handling.
- Rust CLI presents clearer grouped choices, shows only available tool actions, reports relevant file-type/tool configuration, waits for launched tools, and re-analyzes groups after tools return.
- Added focused coverage for action availability, command arguments, tool modes, missing siblings, edit/re-analysis, and the existing `q`/`Q` cancellation behavior.
- Verified with formatting, all Rust tests, Clippy with warnings denied, and a release build.

**CLI refinements — complete:**
- Group reports show `Group x/y` (final total when known, discovered-so-far count otherwise) plus a one-time status snapshot for pending scan/analysis work; prompts are not redrawn while waiting for input.
- `(m) metadata` reprints the current group report.
- `(?) tools/config` lists each offered action with its exact external command, tool mode and configuration status for every file kind.
- The scan summary prints as soon as scanning finishes; timings subtract time spent at prompts.

**Analysis speed — complete:**
- Verified scan copy hashing is parallel with an analysis-favoring heuristic; rich group analysis is a separate FIFO thread and previously rehashed every copy. Interactive pipeline now passes scanner `FileInfo` snapshots to group analysis, validating size/mtime and re-hashing stale entries; copies are hashed once per scan.
- Scan/analysis still overlap across directories. There is no in-process OS priority; inherited `nice`/`ionice` remains the intended control. `--wait-for-*` changes prompt timing, not scheduling.

**Multi-copy reports — complete:**
- Added `sample_files/multi-three/` (3 files) and `sample_files/multi-four/` (4 files) outside the frozen `sample-files/` fixture used by Python contracts.
- Groups with 3+ files render one wide table when terminal width allows (headers wrap to 2–3 lines); narrow terminals keep the existing per-copy tables.

### ✓ Step 5: Rust TUI

**TUI migration — complete for core parity**
Status: Ratatui frontend is implemented on the existing scanner/analysis/resolve core. `resolve --tui` and bare TTY invocation launch it; `--no-tui` forces CLI fallback. Choices are buffered until scan/analysis complete; `q` finishes outstanding work, while `Q` cancels and writes nothing only while work is pending. Ctrl-C maps to the same interrupt. Python remains the read-only reference.
1. ✓ Reused scanner directory/group events; `tui::session::Session` streams findings and analysis, and `App` records choices for safe `finish()`.
   1. ✓ Main split is left / right, separator movable by mouse.
   2. ✓ Left side lists all groups found.
   3. ✓ Right side shows the selected group with detail tabs (`meta`, `files`, `diff`, `log`) and a file-detail pane; text files show the first 20 lines.
   4. ✓ Bottom action pane offers the available CLI actions as buttons.
   5. ✓ Bottom status rows reuse the CLI progress style.
2. ✓ Added seven PTY contracts in `rust/tests/tui.rs` for dry-run rendering, recorded skip, real keep-base resolution, forced cancel, Ctrl-C exit, quit with no groups and non-TTY rejection.
3. ✓ Validation: `cargo fmt`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 133 Rust tests, release build, and shared executable contracts (7 passed, 1 skipped) are green.
4. Remaining: Windows terminal verification and frozen Python `mise run check` failures (for example, 11 vs 9 groups) are outside this milestone.

**Feedback follow-ups — complete**
- Final status row replaces the last scanned path with the shared `ScanProgress::summary` once scanning ends; live counters, elapsed time and ETA now come from shared `progress.rs` helpers used by both CLI and TUI.
- Force quit disappears from CLI and TUI prompts as soon as scanning and analysis finish; `q` remains available. With no groups, TUI still offers `q` and `Q` while work is pending, then only `q`.
- Group count moved to the top title row; the right pane has a visible bordered tab bar with mouse-selectable tabs. Action buttons, group rows, file rows and the separator remain mouse targets.
- Ctrl-C triggers force quit while work is pending and ordinary quit when all work is done.

**Progress/status refinements — complete**
- User requirements recorded 2026-11-27:
  - TUI `q` while scan/analysis is pending must show the same CLI progress bar as the CLI path until all work is done, unless progress is disabled.
  - Remove/collapse the third bottom status row; the last scanned path must not linger after completion.
  - `analysis x/y` must track rich group analysis, not provisional scanner copies; `14/14` must not appear while the left pane still shows analysis in progress.
  - Elapsed time must stop at scan+analysis completion in both CLI and TUI; time spent deciding is excluded.
  - The leading elapsed counter stays visible after completion and shows final time; `ready` is shown differently in the first row; decided/error counts move into the first row.
  - Record user-entered/decided requirements in the current plan; `AGENTS.md` now states this convention.
- Implementation: `TuiOptions.show_progress` propagates CLI `--progress`/`--no-progress`; TUI `q` with pending work leaves the alternate screen and refreshes the shared `ScanProgress` bar until scan + group analysis finish, then prints the summary.
- Implementation: `Session` freezes `final_elapsed`/`final_summary` at completion; status uses `group_analysis_counts()` and `final_progress_line()`; bottom pane is two rows with timing, phase, decided/error counters and a final summary instead of a lingering path.
- Implementation: CLI prints `ScanProgress::summary` once when the last group analysis lands, not after decisions.
- Validation: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 135 Rust tests (including PTY), release build, and shared executable contracts (7 passed, 1 skipped) are green.

**Status wording, directory counts and error visibility — complete**
- User observations recorded 2026-11-27:
  - After scanning, row 1 showed `scan 28 files, 5 dirs, analysis 13/13` while row 2 showed `scan complete: 28 files, 6 dirs, 14 copies`; another scan differed by 4 dirs (5631 vs 5635).
  - Asked why the directory counters differ, what `14 copies` means, and requested row 2 show discovery and analysis times instead of redundant counts.
  - Requested consistent wording: the UI currently says `scan` for the discovery phase, while `scan complete` covers discovery + analysis.
  - Asked where errors are shown in CLI and TUI, including scan errors and errors hidden by `--no-progress`/TUI.
- Explanation: live `dirs` counted `Event::Directory` for discovered child directories before canonical dedupe and excluded seed roots; final `ScanResult.directory_count` counts unique canonical directories including roots. `copies` were provisional per-conflict analyses, not groups.
- Implementation: `Session::record` reconciles status files/dirs/queued copies with the authoritative `ScanResult`; status labels use `discovery` for file/dir enumeration and `analysis … groups` in TUI / `conflicts` in CLI.
- Implementation: TUI row 2 now shows `discovery …; analysis …; total …` instead of repeating counts; CLI summary says `conflict files` and keeps counts plus phase timings.
- Implementation: scan errors always print to CLI stderr, including with `--no-progress`; TUI records error messages and shows them in a new `errors` tab alongside group analysis failures, with the count in row 1.
- Validation: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 137 Rust tests (including PTY), release build, and shared executable contracts (7 passed, 1 skipped) are green.

**Fine-tuning round — complete**
- User requirements recorded 2026-11-27:
  - `scan` is the whole command and includes `discovery` and `analysis` phases; generated CLI/TUI output should share wording and text.
  - User-facing wording says `conflicts`, not `groups`; users may not know what a group is.
  - Swap quit actions: `(q) quit` performs the current force-quit action; while scanning, `(Q) quit when scan is done` waits for completion. Use that wording.
  - ETA does not work, even after scanning the same directory repeatedly; fix or remove it.
  - Selected tab highlight is hard to see; improve it.
  - Add `press (h) to list keyboard shortcuts` in the second bottom row and explain all supported keys.
  - Hide tabs that have no content; start with `log` until a conflict is selected.
  - Improve mouse/keyboard responsiveness while scanning.
  - If supported (e.g. kitty graphics protocol), show scaled images side by side in the diff tab; otherwise fall back gracefully.
- Implementation: unified CLI/TUI analysis wording to `conflicts`; `progress::conflict_count` formats counts consistently; `scan` remains the full command with `discovery` and `analysis` phases.
- Implementation: swapped `(q)` and `(Q)` in prompts/actions/TUI; both remain available, `q` cancels pending work and `Q` waits; `Esc`/Ctrl-C interrupt.
- Implementation: removed unreliable ETA; progress shows elapsed time and phase counters only.
- Implementation: stronger selected-tab fill, `(h)` help tab with full key list, bottom hint row, dynamic tabs (log always; meta/files/diff only with selected conflict; errors only with failures; help always), initial log tab.
- Implementation: event loop waits briefly for input, drains queued events, then polls workers without blocking; inline image pairs use kitty graphics protocol when advertised and fall back to text.
- Compatibility: frozen `scan` executable contract still expects `1 conflict group(s)`, so the scan summary emits the user-facing `1 conflict` line plus a legacy alias line; Python tests stay untouched.
- Validation: `cargo fmt --check`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 140 Rust tests (including PTY), release build, and shared executable contracts (7 passed, 1 skipped) are green.

**Next feedback round — complete**
- User feedback recorded 2026-11-27:
  - Mouse tab clicks are off by one for `diff` → `log`; hit-test widths do not match rendered tab widths.
  - Done progress row shows `00:00:09` while `discovery 0.1s`, `analysis 0.8s`, `total 9.5s`; investigate unaccounted time, likely prompt/user-input waiting included in phase timings.
  - Hide `(Q) quit when scan is done` once scan and analysis are complete.
  - Inline images currently overlap panes and are blurry; remove automatic overlay and make image viewing an explicit action that uses a tab.
  - `(v)` audio view currently plays both tracks at once; mpv cannot be controlled and writes stray terminal output.
  - Scan for GUI audio players and offer one as the GUI audio action when available.
  - View actions should target one file: TUI single-file actions only from the `files` tab for the selected file; CLI should ask which file to view, with `b` for both where supported and not for audio.
  - Resolution messages such as `moved: …` leak into TUI mode without newlines.
  - Prepare branch for Rust as main project: move Python to a subdirectory, normalize Rust layout/workflows including publishing, update README, and switch version to 0.3.0 with a `rust rewrite` changelog entry.
- Result:
  - Tabs now pad labels to a common width and use the same widths for hit-testing; timing breakdown adds an explicit `waiting` segment.
  - `Q` is hidden from action lists/help once work is complete but still accepted as a shortcut; `q` remains immediate quit.
  - Images use an explicit `images` tab with kitty output confined to that pane and Lanczos scaling; no automatic overlay on `diff`.
  - View/edit commands accept a selected file from the TUI `files` tab; CLI asks for a file and supports `b` for both except audio. Audio opens one file, prefers GUI players, and GUI launches discard stdout/stderr.
  - TUI summary suppresses per-file `moved:`/`would move:` lines and prints remaining summary with CRLF.
  - Rust moved to repo root as version 0.3.0; Python reference and fixtures moved under `python/`; README/AGENTS/CI/publish workflows updated for Rust-first publishing.
  - Validation: `cargo fmt --all`, `cargo check --all-targets`, `cargo clippy --all-targets -- -D warnings`, 143 Rust tests (including PTY), release build, and frozen executable contract against `target/release/deconflict` (7 passed, 1 skipped) are green.
  - Frozen Python suite remains non-gating: `test_cli.py`/`test_engine.py`/`test_scan.py` diverge from expanded sample fixtures; Python sources/tests were not modified. CI keeps the suite as a signal and gates on Rust checks plus the shared executable contract.

**Latest feedback round — done**
- User feedback recorded 2026-11-27:
  - Document how `waiting` time is counted in README near the end.
  - Colors in the meta diff table are lost; restore them and reuse the same colors in the `files` tab table.
  - `?` no longer shows the command/help list.
  - In the `files` tab, selected-file details should also show diff / newer / older like the meta table.
  - Done: README `## Timing breakdown` documents `waiting = total - max(discovery, analysis)` and excluded CLI prompt pauses.
  - Done: `CellTone` is shared between report and TUI; `ansi_line` renders metadata-table colors again; `files` table uses the same tones for size/mtime differences.
  - Done: `?` always opens the command list and `config_help` works without a selected/analyzed conflict.
  - Done: `files` tab detail header shows content/size/modified relations; unit + PTY tests added.
  - Validation: fmt, clippy, all Rust tests (76 lib + 27 binary + 34 integration + 10 PTY), release build and frozen executable contract (7 passed, 1 skipped) green.

**Files-tab readability feedback — done**
- User feedback recorded 2026-11-27:
  - `files` tab `size` column is too narrow to show the diff annotation.
  - Colors in the selected file row/column are hard to read.
  - Done: `files` size column widened from 20 to 26 columns so `(↑ 19 B)`/`(↓ …)` diffs fit; PTY contract asserts the full annotation.
  - Done: selected cells use dark-gray background with readable foreground (white for untinted cells), no DIM modifier; `NO_COLOR` stays bold-only.
  - Done: unit test covers selected-cell contrast.
  - `sample-files/` kept at repo root by user decision; Rust media test updated to the root path. Python tests still pointing at `python/sample-files` are part of the reference to retire.
  - Validation: fmt, clippy, all Rust tests (76 lib + 28 binary + 34 integration + 10 PTY), release build and frozen executable contract (7 passed, 1 skipped) green.

**Auto-focus feedback — done**
- User feedback recorded 2026-11-27:
  - Start on `log`, then switch to `meta` as soon as the first conflict group appears; do not override tab choices after that.
  - Done: `App::auto_focus_first_group` switches once on the first group; unit + PTY coverage added.
  - Validation: fmt, clippy, all Rust tests (76 lib + 29 binary + 34 integration + 10 PTY), release build green.

**Files-tab comparison feedback — done**
- User feedback recorded 2026-11-27:
  - Left/right arrows switch tabs; documented in `(h)` help.
  - `files` tab compares the selected file to `#0`; selecting `#0` prompts to choose a copy to compare against the base.
  - File detail shows size delta as `↑`/`↓` plus a human-readable difference instead of `smaller`/`larger`.
  - Selected cells use a darker 256-color background with readable foreground.
  - File detail shows analysis findings: newest, largest, additions-only/deletions-only/changed content, and recommendation status.
  - Added `analysis::content_finding` plus Rust unit and PTY contracts.
  - Validation: fmt, clippy, all Rust tests (77 lib + 30 binary + 7 cache + 12 cli + 14 core + 1 resolve + 12 PTY), release build and frozen executable contract (7 passed, 1 skipped) green.

**Selection and command feedback — done**
- User feedback recorded 2026-11-28:
  - Conflict list shows `(Nx)` when a group has more than two files.
  - Built-in `diff` uses the selected file in multi-file groups; `text_diff_for` added with unit coverage.
  - `App::selected_view_path` now follows the base-first `files` table order, so external tools and `(?)` target the selected file consistently.
  - `(?)` shows `file type: <kind>` plus concrete commands for tool actions on the selected file.
  - Validation: fmt, clippy, all Rust tests (78 lib + 30 binary + 7 cache + 12 cli + 14 core + 1 resolve + 15 PTY), release build and frozen executable contract (7 passed, 1 skipped) green.

**(?) help scope — done**
- User feedback recorded 2026-11-28:
  - `(?)` now lists only file-type actions: diff/view/metadata/tool commands.
  - Removed keep/resolve, skip, tools/config and both quit entries from the help text; the action box already shows them.
  - Added `file_type_actions` unit coverage.
  - Validation: fmt, clippy, all Rust tests (78 lib + 31 binary + 7 cache + 12 cli + 14 core + 1 resolve + 15 PTY) green.

**Pane scrolling — done**
- User feedback recorded 2026-11-28:
  - Conflict list and right-pane tabs now render a ratatui scrollbar whenever content exceeds the viewport.
  - Mouse wheel scrolls the pane under the pointer; scrollbar drag maps track position to scroll offset.
  - Shift+Up/Down and Shift+PageUp/PageDown scroll the right pane; in `files`, overflowing file detail wins over the file table.
  - PageUp/PageDown and Ctrl+PageUp/PageDown page the conflict list; Ctrl+Up/Down still select conflicts.
  - File detail findings are one per line and text preview cap is 200 scrollable lines.
  - Validation: fmt, clippy, all Rust tests (78 lib + 35 binary + 7 cache + 12 cli + 14 core + 1 resolve + 15 PTY) green.
  - Known limitation accepted for now: scrollbar thumb length is approximate because wrapped line counts are estimated.

**Plain terminal output and (?) polish — done**
- User feedback recorded 2026-11-28:
  - Plain-terminal tools now stay inside the alternate screen, capture stdout/stderr with `Command::output()`, and write the result into `diff_text`.
  - `finish_tool` switches to `Tab::Diff`, clears config help and resets the diff scroll offset.
  - `(?)` also excludes `(m) metadata`; the expected action keys are diff/images/tool commands only.
  - Tool mode labels use the bare `ToolMode` debug name (`Tui`, `PlainTerminal`, `Gui`) instead of `Some(...)`.
  - Validation: fmt, clippy, all Rust tests (78 lib + 37 binary + 7 cache + 12 cli + 14 core + 1 resolve + 15 PTY) green.

**Main/details labels, paths, copy and unintended decisions — done**
- User feedback recorded 2026-11-28:
  - Show the complete conflict group path first in `main` tab.
  - Rename `meta` tab to `main`, and `diff` tab to `details`.
  - When a tool will write output to `details`, switch tabs immediately as launch feedback.
  - Pane content cannot be selected/copied; add a practical way to copy active pane text, especially the log.
  - Bug found: kitty image escapes used non-zero image IDs without `q=2`; kitty ACK reports (`i=1,p=1`, `i=2,p=1`) were parsed by crossterm as real `1`/`2` keys and recorded keep-copy decisions.
- Implemented:
  - `group_path(entry)` renders the full conflict group path as the first `main` line; `main_lines` is shared by rendering and copy.
  - `Tab::{Main, Details}` with titles `main`/`details`; names propagated through app, views, help and tests.
  - Tool activation switches to `details` immediately and shows `launching: <label>` until output arrives.
  - `y` copies the active pane through OSC 52 (`src/tui/clipboard.rs`, 32 KiB cap, char-boundary safe).
  - All kitty graphics commands include `q=2`; unit test asserts clear and pair escapes suppress ACKs.
- PTY tests are serialized inside `tests/tui.rs` to avoid parallel-run starvation/timeouts, and title assertions no longer require contiguous `file detail` text across diff frames; they assert stable pane content and the copy prompt instead.
- Crash recovery after disk-full: uncommitted tree survived; incomplete `Tab` enum rename was fixed. `git fsck` clean.
- Validation: fmt, clippy, all Rust tests (78 lib + 46 binary + 7 cache + 12 cli + 14 core + 1 resolve + 18 PTY = 176) and release build green; executable contract 7 passed, 1 skipped.

**Files list/detail divider — done**
- User request recorded 2026-12-04: the divider between the files list and its detail pane must be draggable, and its position must survive group and tab switches for the run.
- Implementation: `App::file_split_percent` persists the list share; `draw_files` derives clamped list/detail heights from it; mouse down/drag/up handles the horizontal divider in the `files` tab.
- Tests: divider mapping/clamping, height ratios, and persistence across tab changes.
- Validation: fmt, clippy and all Rust tests green.

**Files size column — done**
- User request recorded 2026-12-04: calculate the size column width from the actual size/delta strings instead of keeping it fixed at 26 columns.
- Implementation: precomputed size cells feed `size_column_width`, bounded by the available table width; filename truncation uses the same dynamic width.
- Test: column width follows cell widths and clamps to available space.
- Validation: fmt, clippy and all Rust tests green.

**Release pipeline and 0.3.0-rc.1 — triggered**
- User decision recorded 2026-12-04: convert the unpublished `0.3.0` to `0.3.0-rc.1`; release tags may point at the `wip/rust-cli` branch, so no merge to `main` is required.
- Implementation: reusable `ci.yml` (`workflow_call`), new `release.yml` with CI gate, cross-OS release builds and one checksummed GitHub Release job, and stable-tag guards on crates.io/PyPI jobs in `publish.yml`.
- Version bumped in `Cargo.toml`, `Cargo.lock`, `python/pyproject.toml`, `python/uv.lock`, README and AGENTS.md.
- CHANGELOG moves current work under `0.3.0-rc.1`; README documents prerelease vs stable publishing.
- Validation: fmt, clippy, Rust tests and executable contract green; workflow YAML parsed locally where possible.
- First GitHub prerelease tag `v0.3.0-rc.1` was pushed 2026-12-04; its CI failures are recorded below.

**CI hardening after first prerelease run — done**
- First `v0.3.0-rc.1` release run: `ci / rust (ubuntu-latest)` failed 2 PTY tests, `ci / rust (macos-latest)` failed 4 path-dependent lib tests, `ci / rust (windows-latest)` failed Clippy, and `python-reference` failed as the known non-gating frozen suite; release/build jobs were skipped.
- Logs for run [47332047049](https://github.com/ptandler/deconflict/actions/runs/47332047049) were retrieved from GitHub Actions; `gh` is now installed and authenticated locally.
- Fixes: Windows-only unused `now` and `needless_bool`; boxed `fs::ReadDir`/continuation to remove `large_enum_variant`; canonicalized temp paths in macOS-sensitive cache/resolve/scan tests; PTY contract waits and assertions now use a `vt100` terminal screen instead of mixed incremental ANSI output.
- `python-reference` keeps the frozen signal but `continue-on-error` moved to the test step so the job itself is green.
- Validation: fmt, clippy, all Rust tests (78 lib + 46 binary + 7 cache + 12 cli + 14 core + 1 resolve + 18 PTY = 176), release build and executable contract (7 passed, 1 skipped) green.
- User decision recorded 2026-12-04: retry the prerelease as `v0.3.0-rc.2` after checks pass; the retry tag must match the package version.
- Retry `v0.3.0-rc.2`: versions aligned; `mise run check`, locked Rust tests/build, release build and executable contract passed (176 Rust tests; 7 contract passed, 1 skipped). The frozen Python suite had 69 failures and 84 passes from its known fixture mismatch; it remains explicitly non-gating in CI.
- `v0.3.0-rc.2` was pushed: Linux passed; macOS failed on invalid UTF-8 filenames and `/var` resolving to `/private/var`; Windows failed because the Python cache test used POSIX path strings.
- Fix platform-specific test fixtures: run raw-byte filename coverage on Linux only, canonicalize the symlink test root, and pass native Unicode paths to Python.
- `v0.3.0-rc.3` local validation passed: `mise run check` (176 Rust tests), locked Rust tests/build, release build, and executable contract (7 passed, 1 skipped). The Python reference remains non-gating due to its known fixture mismatch.
- `v0.3.0-rc.3` GitHub validation: Linux and macOS passed; Windows failed in resolve-related CLI tests because `same_identity` always returned false on non-Unix platforms.
- Windows revalidation now compares creation time, last-write time and file size using stable `MetadataExt` methods.
- `v0.3.0-rc.4` local validation passed: `mise run check` (176 Rust tests), locked Rust tests/build, release build, and executable contract (7 passed, 1 skipped). The Windows-specific branch requires GitHub CI validation.
- `v0.3.0-rc.4` GitHub run: Linux and executable contract passed; macOS failed `tui_tool_launch_switches_to_details` because the PTY assertion missed transient launch feedback; the test now checks emitted terminal output and passes locally.
- Windows resolver tests passed; `help_maps_actions_to_their_commands` failed because `/bin/echo` is unavailable on Windows. The fixture now uses the current test executable as its configured audio tool and passes locally.
- `v0.3.0-rc.5` local `mise run check` passed: formatting, Clippy, and all 176 Rust tests. Cross-platform CI remains to be verified.
- `v0.3.0-rc.5` Windows CI now reaches PTY tests but all fail in fixture setup: `File::set_modified` returns access denied because files are opened read-only. Fix the fixture handle access and retry.
- The TUI fixture now opens files writable before setting timestamps; all 18 TUI tests pass locally.
- `v0.3.0-rc.6` passed Linux and macOS, including the PTY feedback fix. Windows PTY integration still receives no bytes from ConPTY, so its 17 PTY cases each time out; the TUI unit tests and non-TTY contract do pass.
- Mark PTY-driven integration tests ignored on Windows with the harness limitation recorded, then retry as `v0.3.0-rc.7`.
- `v0.3.0-rc.7` passed local formatting, Clippy, all 176 Rust tests, release build and executable contract (7 passed, 1 skipped). Pushed as `eacca26` and tagged; GitHub run [47368708363](https://github.com/ptandler/deconflict/actions/runs/47368708363) passed all checks and release builds; Windows ignored the 17 PTY-driven TUI tests and passed the remaining suite.

**Explorer, diff and completion actions — complete (2026-12-04)**
- User requested a portable action to reveal a selected file in the system file explorer from `files`, open the containing directory from other tabs, expose GUI diff (`g`) anywhere diff actions are available, and automatically exit the TUI after all conflicts are skipped or resolved.
- `file_manager` detection delegates to native defaults: Explorer selects the file on Windows, Finder reveals it on macOS, and Linux opens its containing folder with `xdg-open`/`gio` (Linux has no cross-desktop file-selection protocol). The tool can be overridden in `[tools]`.
- TUI `r` uses the selected `files` entry or the conflict directory elsewhere. Diff tool actions remain visible outside `files`; scan completion plus analysis completion and all groups decided triggers exit, while an empty scan stays open.
- Validation: formatting and all 181 Rust tests pass, including PTY cases for auto-exit after skip and resolve. Release prep also simplified `src/tui.rs:74` so strict Clippy passes.

**Next release candidate — complete**
- User requested creating the next prerelease after `v0.3.0-rc.7`, including the pending TUI changes.
- Aligned Cargo/Python package versions, lockfiles, README and AGENTS to `0.3.0-rc.8`; moved the latest changes into the dated changelog entry. Simplified an equivalent boolean expression so the release's strict Clippy gate passes.
- Local release gates passed: formatting, strict Clippy, locked all-target Rust tests (181 total), locked release build, and executable contract (7 passed, 1 skipped).
- Commit `9b2210e` was tagged and pushed as `v0.3.0-rc.8`. After two GitHub-hosted macOS ARM runner-capacity cancellations, retry attempt 3 succeeded: all Linux/macOS/Windows builds passed and the GitHub prerelease with binaries and `SHA256SUMS` was created ([workflow run](https://github.com/ptandler/deconflict/actions/runs/47383405628)).

- `main.rs` is process startup and dispatch only.
- Core modules remain UI-free and reusable.
- Config, commands and progress are separate concerns with explicit interfaces.
- Tests for public behavior belong in `tests/`; private unit tests stay beside implementation.


## Next improvements

### Release/version task
- The root task uses `cargo set-version` (cargo-edit) for Rust and keeps the existing Keep a Changelog helper. Cargo has no native Keep a Changelog support; the frozen Python package version is not synced.
- Validation: task syntax, mise task registration, Python version dry-run and whitespace checks passed. `cargo-edit` is not installed locally; the task reports its install command.

### Python archive cleanup
- Created `releases/python` from pre-Rust `main` and fast-forwarded the Rust branch to `main`.
- Removed the Python app, package metadata, old tests and PyPI publish job; retained the Rust CLI contract test and cache-format compatibility reference. Python versions are no longer synced.
- Removed and ignored the local `config.dev.toml`; its prior history contains only a temporary path and remains in already-pushed commits. `sample-files-personal/` was already ignored; no tracked credentials were found.
- Validation: 191 Rust tests, formatting, strict Clippy, release build, Python CLI contracts (7 passed, 1 skipped), Cargo package contents and tracked-file credential scan passed.

Status (2026-12-08): complete.

- [x] Files details show the complete selected filename; long table names preserve their distinctive suffix.
- [x] Main, files, details and images tab titles include the selected conflict path.
- [x] GUI launch details show the exact command and arguments.
- [x] LibreOffice comparison opens both documents and explains how to start comparison in Tools > Compare Document; removed the unsupported `--compare` argument.
- [x] Tool discovery prefers system openers for audio, images, office documents and video, adds common alternatives, and prints installed alternatives with their `[tools]` overrides in scan/setup/config output.
- [x] Added help text for previously undocumented CLI options.
- [x] Prepared `cargo install` and `cargo binstall` publishing metadata, target-named release assets, package contents, and installation documentation.
- Validation: 191 Rust tests, formatting, strict Clippy, release build, Cargo package verification, and executable contracts (7 passed, 1 skipped) passed. The focused GUI-command PTY test also passed.
- Cargo package verification reports the existing lockfile's yanked `pin-project-lite v0.2.18` (through target-specific `js-sys` dependencies); packaging succeeds and the lockfile was left unchanged. Cargo Binstall installation and the GitHub release workflow were not exercised end-to-end.

### Quality gates and dependency cooldown — done (2026-12-20)
- User requested `cargo-audit` + `cargo-machete`, Dependabot cooldown, audit fixes and a pipeline review because deconflict runs with privileged permissions.
- Decision recorded: 7-day Dependabot cooldown for Cargo and GitHub Actions, consistent with the user's 4–7 day work-project policy.
- `mise.toml` and CI now run `cargo machete`, `cargo audit` and `cargo deny check`; CI/release Clippy uses `--all-targets --all-features --locked`, tests use `--locked`, and CI declares read-only `contents` permission.
- Added `.github/dependabot.yml` with weekly Cargo and GitHub Actions updates and `cooldown.default-days: 7`.
- Dependency fixes: `serde_json` to 1.0.157, `serde`/`serde_core`/`serde_derive` to 1.0.230, `pin-project-lite` to 0.2.19, `quick-xml` to 0.41.0. `cargo audit` passes with only unmaintained warnings for `chrono` and transitive `paste`.
- Added `deny.toml`: advisories with yanked denied and `RUSTSEC-2026-0543` ignored until 2027-06-30, SPDX license allowlist, duplicate/wildcard bans reported, and only crates.io sources allowed. Direct git/unknown registries fail the check.
- Validation: `cargo fmt --all -- --check`, strict Clippy, locked all-target tests, `cargo machete`, `cargo audit` and `cargo deny check` all green.

### CI, v0.3.0 release and dependency PR triage (2026-12-27)
- User decision: defer crates.io publishing to reduce maintenance; GitHub Release binaries are the primary distribution. Add x86_64 macOS and aarch64 Linux artifacts. Document mise installs from both release binaries and tagged Git source.
- Fixed macOS-only PTY assertions that assumed full absolute paths/commands fit in fixed-width TUI panes; title prefixes and the complete selected filename remain covered. All 20 TUI PTY tests pass locally.
- The v0.3.0 crates.io publish failed because the repository Actions secret was absent; the user chose not to publish to crates.io for now. Release CI was cancelled, so build jobs were skipped.
- Full local quality gates pass: format, strict Clippy, locked all-target tests, `cargo machete`, `cargo audit` and `cargo deny check`.
- Dependabot PRs #3–#11 still need the CI fix on GitHub and required reviews before merge. The older Pillow PR #1 is stale: it updates an old Python `uv.lock`/Pillow 12-to-13 dependency, while `main` is now Rust-only for application code and has no `uv.lock` or Pillow runtime dependency; close it rather than merge or recreate it. `uv.lock` remains only on the intentional `releases/python` legacy branch and contains the old Python dependency set; no separate obsolete package cleanup is indicated on `main`.
- Removed the crates.io publish workflow and Cargo Binstall metadata. Release builds now target x86_64/ARM64 Linux, x86_64/ARM64 macOS and x86_64 Windows on native GitHub runners.
- README install guidance now covers mise's raw GitHub release assets, mise's Cargo/Git source install, and a local source checkout; release notes no longer claim crates.io publication.
- Validation: README mise TOML parses with all five platform mappings; formatting, strict Clippy, locked all-target tests, `cargo machete`, `cargo audit`, `cargo deny check`, and `git diff --check` pass. The expanded hosted release matrix still needs validation by a tag run.

### Dependabot auto-merge (2026-12-27)
- User requested automatically merging Dependabot updates after CI succeeds.
- Repository auto-merge is disabled; the `main` ruleset requires one approval but does not require CI status checks. Automation must gate on successful CI explicitly and preserve the existing review requirement.
- Added a `workflow_run` handler that enables squash auto-merge only after successful `ci` on the Dependabot PR's current head SHA. It uses only GitHub API metadata and does not check out or execute PR code.
- Enabled repository auto-merge. The existing required approval remains in force; auto-merge waits for that review and does not bypass the ruleset.
- Validation: repository API confirms auto-merge is enabled, the PR/SHA filter matches an open Dependabot PR, and `git diff --check` passes.

### Dependency update task (complete, 2026-12-27)
- User requested updating direct and transitive dependencies and a `mise run dep-update` task that discovers available updates, applies them one at a time, runs checks and commits each passing update before continuing, then reports successes and failures.
- `mise run dep-update` uses `cargo-outdated` and `cargo-edit`, reports the initial update count and per-update progress, checks each candidate, reverts failures and commits passing updates.
- Updated 9 direct and 29 transitive dependencies; `mise run check` passed for each committed update. Final dry run reports no available updates.
- `r-efi` 5.3.0 -> 7.2.0 initially made no lockfile change; updating `getrandom` to 0.4.4 later removed that candidate from the graph.
- 2027-01-01: User reported `cargo update --package serde_json@1.0.158` did not match a package because that version was not yet in the lockfile. `mise run check` passes in this checkout; use Cargo's `--precise` selector and verify with a dry run.
- Fixed the updater to select by package name/current lockfile version and pass the desired version using `--precise`; this works for direct and transitive updates before the target version is in `Cargo.lock`.
- Reproduced the old command's failure and confirmed `cargo update --package serde_json --precise 1.0.158 --dry-run` resolves the requested update.
- 2027-01-02: User reported ambiguous package selection when multiple locked versions share a name (`bitflags` 1.3.2 and 2.13.2). Refine the selector to include the currently locked version, then use `--precise` for the target.
- Updated the selector to `name@current` plus `--precise target`; Cargo's dry run now selects `bitflags@2.13.2` unambiguously and resolves 2.13.4.

### PR review guidelines and PRs #2/#12 review (2026-12-27)
- Reviewed PR #2 and PR #12 for architecture, Rust quality, security, cross-platform behavior, tests and compatibility.
- Security review found no concrete vulnerabilities in either PR.
- Code review found no significant issues in PR #2. PR #12 has one medium-confidence bug: GUI `Child` handles are discarded in `src/interactive/prompt.rs`, so Unix processes may remain unreaped/zombie until process exit; the TUI has a similar existing pattern.
- Added a concise pull-request review checklist to `AGENTS.md` and `.github/instructions/rust.instructions.md`, covering layered dependency direction and concern boundaries, Rust gates, security/filesystem/subprocess safety, platform parity, compatibility and test quality.
- Architecture is layered as `main -> CLI/TUI frontend -> UI-free core`; the frontend-to-core direction is now enforced by `arch-lint`.

### Architecture check (done, 2026-12-27)
- Added pinned arch-lint 0.13.1 in mise and as a dedicated Ubuntu CI job; `mise run check` includes `cargo arch-lint check`.
- Added `arch-lint.toml` to enforce frontend-to-core layering; disabled the unrelated default unwrap rule so the check stays architecture-focused.
- Validation: full `mise run check` passes; arch-lint analyzes 34 Rust files and reports no violations. The dependency graph contains 62 frontend → core references.
- Rule review: enabled `no-blanket-allow` and `no-block-on-in-async` as error gates; both pass with no findings. Deferred broader rules because current reports are noisy or conflict with this synchronous CLI/TUI and its existing public API documentation.

### Conditional TUI startup — done (2026-12-27)
- User requirement: add `--tui-if-conflicts`; when enabled, do not enter the TUI if the completed scan has no conflicts.
- Implemented for bare TTY invocation and explicit `resolve --tui`. The same scan session is reused; TUI starts as soon as a conflict appears. A successful empty scan prints `no conflicts found` and exits. Default behavior is unchanged.
- Documented the flag and added PTY contracts for empty and non-empty bare scans.
- Validation: formatting, all 194 Rust tests, and strict Clippy passed.

### Conditional TUI empty-scan error handling — done (2026-12-27)
- User reported that scanning `/etc` with `--tui-if-conflicts` still opened an empty TUI. Reproduced permission errors under protected `/etc` directories.
- Requirement: skip the TUI when the completed scan has no conflicts even if it has errors; surface the incomplete-scan error and nonzero exit instead of implying the scan succeeded.
- Changed the empty-result gate to run `Session::finish()` even with scan errors, so its existing incomplete-scan error is reported and the command exits nonzero without entering the TUI. Scans with conflicts still show the TUI and its error view.
- Added a PTY regression for an empty but incomplete scan.
- Validation: format, all 195 Rust tests, strict Clippy, release build, and `git diff --check` passed. A release PTY run against `/etc` reported the incomplete scan, exited 2, and did not enter the TUI.

### Feature merge and worktree cleanup — done (2026-12-27)
- User requested merging `--tui-if-conflicts` to `main` and cleaning up old worktrees and branches after PR #2 merged.
- Merged the feature into `main`; all 208 Rust tests, formatting, and `git diff --check` passed after the merge.
- Removed the temporary feature and PR #2 worktrees and their local branches, plus the already-merged `pr-2` branch. Kept main's newer workflow pins; the old PR #2 integration branch had stale pin downgrades.
- Retained the PR #2 integration record: its Windows path/config/cache/backup fixes are merged and validated.

### Progress-label test — done (2027-01-01)
- User reported `progress_labels_distinguish_discovery_from_analysis` failing on `main`.
- The test asserts the wide-terminal wording, but `set_progress_message` chooses compact wording when stderr is under 100 columns. Keep the implementation and make the assertion accept either width-dependent format.
- Updated the regression assertion to accept wide and compact discovery labels while still checking directory and analysis counters.
- Validation: the focused test and full `mise run check` pass.
