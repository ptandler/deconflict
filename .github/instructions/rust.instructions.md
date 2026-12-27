---
description: "Use when writing or refactoring Rust code in this workspace. Covers architecture, CLI boundaries, testing, and maintainability."
applyTo: "rust/**/*.rs"
---

# Rust maintainability instructions

## Architecture

- Keep `src/main.rs` limited to process startup and command dispatch. Put argument types, config loading, and command implementations in focused modules.
- Keep UI-free logic in `src/lib.rs` modules. The CLI may depend on core types, but core modules must not depend on Clap or terminal rendering.
- Prefer one concern per module. Split a module when it repeatedly exceeds roughly 500 lines or mixes discovery, presentation, configuration, or mutation.
- Keep public APIs small and explicit. Use `pub(crate)` unless external reuse or integration tests require `pub`; avoid exporting implementation details.
- Use typed inputs and errors instead of `Result<T, String>` when a module can represent failure structurally. Preserve useful context at module boundaries.
- One config source of truth: parse/effective-config logic belongs in `config.rs`, path expansion in `paths.rs`, and CLI overrides in a CLI-specific module.
- Commands belong in `cli/` or `commands/` modules by concern (`scan`, `resolve`, `patterns`, `cache`, `setup/config`). Dispatch in `main.rs` should stay thin.
- Put progress rendering behind a UI-oriented trait or observer. The core scanner should emit typed events, not terminal/control-code output.
- Keep filesystem mutation serialization and backup safety in `resolve.rs`; cache writes in `cache.rs`; discovery/scheduling in `scan.rs`.

## Modules and dependencies

- Follow the Rust module system; use `mod` declarations and separate files for implementation, not large catch-all modules.
- Keep dependency direction clear: `main -> cli -> core`; never let core modules depend on the binary crate.
- Prefer constructors/builders and immutable configuration objects for shared setup.
- Reuse existing types instead of duplicating CLI/config/cache representations.
- Do not add dependencies for a problem already solved by an existing small dependency in the project; evaluate maintenance, MSRV, license, API stability, and platform support.

## Progress and cache

- Scanner events are typed and UI-neutral. Add a purpose-specific event for discovery, queued work, completion, and errors.
- Progress observers must tolerate repeated events, out-of-order completion, cancellation, and no terminal.
- Indeterminate work must not claim a known percentage. Use `indicatif` for terminal redraw, 250–600 ms refresh, and width-aware truncation.
- Cached progress estimates are hints, not guarantees. Revalidate them against actual scan totals.
- Keep cache JSON formats compatible with the Python implementation unless a documented migration is complete.
- Sidecars or metadata additions must be optional, removable, and ignored by stale-cache cleanup.
- `--dry-run` and `--no-cache` must never write cache files or metadata sidecars.

## Testing

- Unit tests in `src/...` test private implementation details and fast isolated behavior.
- Integration tests in `rust/tests/` test public library APIs and executable contracts, with separate files for scan, resolve, cache, and media concerns.
- Move CLI-only pure formatting and middle-truncation helpers out of `main.rs` and test them in the owning module or `rust/tests/cli.rs`.
- Fixture tests must copy `sample-files/` into temporary directories; never mutate repository fixtures.
- Test success, dry-run, cancellation, partial failure, missing files, changed files, symlinks, and cache invalidation.
- Test terminal and redirected progress behavior separately: no control sequences for piped output, one redraw line for TTY output.
- Add regression tests before fixing bugs in scanner scheduling or cache invalidation.

## Safety and correctness

- Mutation operations must remain backup-first, revalidate identities, serialize mutations, and log only successful decisions.
- Never allow resolution after an incomplete or cancelled scan.
- Prefer `?` propagation and typed error conversion over ad-hoc `unwrap/expect`, especially in I/O and filesystem paths.
- `expect/unwrap` is acceptable only for invariants proven by construction or tests, and must have a clear comment.
- Minimize unsafe code; do not use unsafe solely for convenience.
- Preserve deterministic output ordering despite parallel discovery and analysis.
- Cancellation must stop scheduling and not mutate sources.

## Pull request review checklist

- Confirm the layered dependency direction: `main -> cli/frontend -> core`. Frontends may depend on core, but core modules must not depend on Clap, terminal rendering, or binary-only code. Flag UI logic in core, direct mutation outside `resolve.rs`, cache writes outside `cache.rs`, discovery/scheduling outside `scan.rs`, or ad-hoc path/config parsing outside `paths.rs`/`config.rs`.
- Treat architecture enforcement as manual until a deterministic boundary test/linter is added. There is no existing module-dependency or import-layer CI check; `cargo-machete` and `cargo-deny` do not verify this architecture.
- Look for Rust correctness and maintainability issues: ownership/borrowing mistakes, error swallowing, panics, resource leaks, races, blocking I/O in async-adjacent or interactive paths, nondeterministic output, and poor public API/type choices.
- Perform a security pass on destructive and external operations: path canonicalization/prefixes, traversal, symlinks, TOCTOU, backup/revalidation, subprocess arguments/stdin, terminal state, process reaping, secrets, and unsafe code.
- Check Linux, macOS and Windows behavior. In particular, verify home/config path resolution, filename case, verbatim/UNC paths, metadata identity, process lifetimes, and PTY/ConPTY assumptions.
- Check compatibility: CLI exits/output, TUI behavior, custom regex, cache/decision-log formats, loser/winner semantics, `--dry-run`, cancellation, and partial/failed scans.
- Require regressions for public behavior in `tests/`; private implementation tests belong beside code. Test success, failure, cancellation, changed/missing files, symlinks and platform branches as applicable.
- Report concrete merge-blocking findings with file/line references and a minimal fix. Treat speculative, style-only and unmeasured performance observations as recommendations unless they cause a demonstrated defect.

## Quality gates

- Run `cargo fmt --all -- --check`.
- Run `cargo test --manifest-path rust/Cargo.toml`.
- Run `cargo clippy --manifest-path rust/Cargo.toml --all-targets -- -D warnings`.
- Run release build and executable contracts for CLI changes.
- Fix all warnings; do not suppress lints without a reason tied to this crate’s compatibility constraints.
- Update the migration plan for meaningful progress, blockers, and validation results.
