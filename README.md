# deconflict — help me solve sync file conflicts!

Interactive resolver for **“conflicted copy”-style sync conflict files**. Supports:

- [Nextcloud](https://nextcloud.com/) `(conflicted copy YYYY-MM-DD HHMMSS)`
- [pacman](https://wiki.archlinux.org/title/Pacman) `.pacnew/.pacsave/.pacorig`
- [Syncthing](https://syncthing.net/) `.sync-conflict-*`

It's pattern-driven and generic, so custom formats can be added via the config.

It is similar to the `pacdiff` for Arch's pacman package manager. In order to be helpful with other file formats and not just plain text, it supports several viewers, editors, diff tools, and also extracts metadata (images, audio, video) and also shows metadata diffs.

![deconflict screenshot](img/deconflict-screenshot.png)

## Install

### Prebuilt Release Binaries from GutHub with `mise`

[`mise`](https://mise.jdx.dev) can install the standalone binaries attached to GitHub Releases:

```sh
mise use -g 'github:ptandler/deconflict'
```

### Build from Sources from GitHub with `mise`

```sh
mise use -g rust cargo-binstall  # ensure you have rust; you may skip `cargo-binstall`
mise use -g 'cargo:ptandler/deconflict'
```

The `mise` Cargo backend builds Git source with Cargo.


### Build from a checkout

```sh
git clone https://github.com/ptandler/deconflict.git
cd deconflict
mise install
mise run build
#  or: cargo install --path .  
#  or: cargo build --release
```

## Usage

- Run `deconflict init-config` once,
- edit `~/.config/deconflict/config.toml`,
- then resolve conflicts:

```sh
deconflict                       # scan configured dirs, then interactive resolution/TUI
deconflict ~/Sync                # scan a specific dir
deconflict --tui-if-conflicts    # only show TUI when conflicts are found
deconflict scan --progress       # list conflicts with live progress
deconflict resolve --tui         # full-screen TUI
deconflict resolve --no-tui      # CLI resolver
deconflict resolve --dry-run     # preview without touching the filesystem
deconflict config tools          # show detected external tools
deconflict --help                # all commands and options
```

With `--tui-if-conflicts`, a completed scan with no conflicts skips the TUI. Scan errors are still reported and return a failure status.

## TUI

- `h` opens keyboard shortcuts; Tab/Shift-Tab switch tabs.
- Mouse clicks on tabs and action buttons are supported.
- File tools are offered on the `files` tab and act on the selected file.
- Images have an explicit `images` tab using the kitty graphics protocol when available.
- Audio opens one file at a time; GUI players are preferred.
- `q` quits immediately; `Q` waits for a running scan to complete.

## Resolution

For each conflict group choose base, a copy, keep both, skip, diff, view/edit, metadata or quit. Losers are **moved** to a backup directory outside the scan roots (`~/deconflict-backups/…` by default), never hard-deleted. A JSONL decision log records every choice. `--dry-run` never touches the filesystem.

## Config

`deconflict init-config` writes a documented template to `~/.config/deconflict/config.toml`. `[scan.default_dirs]` and `[scan.enabled_patterns]` are the usual starting points. `[file_types]` maps text, audio, image, video, office and kdbx files to view tools; `[tools]` contains external tool paths.

The system default opener is preferred for audio, images, office documents and video,
followed by installed specialized tools. `scan`, `setup`, and `config tools` show
detected alternatives and the `[tools]` setting to select one.

Built-in patterns: `nextcloud`, `pacman`, `syncthing` (enabled); `dpkg`, `rpm`, `windows-copy` (opt-in). Custom regex patterns go under `[[scan.patterns]]`.

## Development

```sh
mise install
cargo fmt --all
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-targets --locked
cargo machete
cargo audit
cargo deny check
mise run check        # all Rust checks (CI does the same)
mise run dep-update   # checks and commits passing updates individually; requires clean Cargo files and no staged changes
```

Version 0.3.0 is a re-write in Rust with focus on scanning speed. I tried to optimize
for parallel execution of scanning directories and analyzing the conflicting files found
while the TUI (and interactive CLI as well) is already available.

The previous version was generated in Python, see branch [`releases/python`](https://github.com/ptandler/deconflict/tree/releases/python).
The Python-based CLI contract can be run against the Rust binary after `cargo build --release`:

```sh
DECONFLICT_EXECUTABLE="$PWD/target/release/deconflict" \
  uv run --with pytest python -m pytest python/tests/test_executable_contract.py -q
```

Distribution is tag-driven. Any `v*` tag creates a GitHub Release with binaries for
x86_64 and ARM64 Linux, x86_64 and ARM64 macOS, and x86_64 Windows; prerelease tags
such as `v0.3.0-rc.8` become prereleases. Tags can point at any branch; merging to
`main` is not required.

`python/` contains only the executable-contract test harness and the cache-format compatibility reference used by Rust tests.

## Timing breakdown

The final status row reports `discovery`, `analysis`, `waiting` and `total`. All values exclude time explicitly paused by CLI prompts.
- `discovery` spans scan start to the last discovery event;
- `analysis` spans the first to the last analysis event; the two windows may overlap.
- `waiting` is the residual `total - max(discovery, analysis)`: time outside both measured windows, typically interactive decision time in the TUI or other scheduler stalls. It is derived, not a separately measured idle timer.

## Windows

Path handling uses `pathlib`-equivalent Rust APIs; external tool defaults are per-OS and never hard-required. Filename matching is case-insensitive on NT.

## License

MIT

## Thanks &  Contributors

This whole project was generated via opencode and I tried several free models. 🙏

And an even bigger _thank you_ to all contributors! :pray:

- @JanWaldhorn - the first Windows user _and_ first contributor :smile:
