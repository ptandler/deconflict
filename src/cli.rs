use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "deconflict",
    about = "Resolve conflicted-copy-style sync files"
)]
pub(crate) struct Cli {
    #[arg(long, global = true, help = "Use this configuration file")]
    pub(crate) config: Option<PathBuf>,
    #[arg(long, global = true, help = "Override the scanner worker count")]
    pub(crate) workers: Option<usize>,
    #[arg(long, global = true, help = "Override the maximum queued scan tasks")]
    pub(crate) max_in_flight: Option<usize>,
    #[arg(
        long,
        global = true,
        help = "Start the TUI only if the scan finds conflicts"
    )]
    pub(crate) tui_if_conflicts: bool,
    #[arg(
        long,
        global = true,
        help = "Force the interactive CLI instead of the TUI in bare mode"
    )]
    pub(crate) no_tui: bool,
    #[arg(long, help = "Print the program version")]
    pub(crate) version: bool,
    #[arg(help = "Directories for bare interactive mode")]
    pub(crate) dirs: Vec<PathBuf>,
    #[command(subcommand)]
    pub(crate) command: Option<Commands>,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    /// Show the version
    Version,
    /// List or list enabled conflict patterns
    Patterns {
        #[arg(long, help = "Show only built-in enabled patterns")]
        enabled: bool,
    },
    /// Write a documented default config
    InitConfig {
        #[arg(long, help = "Write config to this path instead of the default")]
        path: Option<PathBuf>,
    },
    /// Analyze setup and external tools
    Setup,
    /// Print effective configuration
    Config(ConfigArgs),
    /// Manage the file cache
    Cache(CacheArgs),
    /// Scan directories and list conflicts
    Scan(ScanArgs),
    /// Resolve conflicts
    Resolve(ResolveArgs),
}

#[derive(Args)]
pub(crate) struct ConfigArgs {
    #[arg(long, global = true, help = "Read configuration from this file")]
    pub(crate) path: Option<PathBuf>,
    #[command(subcommand)]
    pub(crate) command: Option<ConfigCommands>,
}

#[derive(Subcommand)]
pub(crate) enum ConfigCommands {
    /// Show tool detection and status
    Tools,
}

#[derive(Args)]
pub(crate) struct CacheArgs {
    #[command(subcommand)]
    pub(crate) command: CacheCommands,
}

#[derive(Subcommand)]
pub(crate) enum CacheCommands {
    /// Remove stale cache files
    Clean {
        #[arg(long, help = "Use this configuration file")]
        config: Option<PathBuf>,
        #[arg(long, help = "Show what would be removed without deleting it")]
        dry_run: bool,
        #[arg(long, help = "Remove all cache entries, including recent entries")]
        all: bool,
        #[arg(long, help = "Remove entries older than this many days")]
        older_than_days: Option<f64>,
    },
}

#[derive(Args)]
pub(crate) struct ScanArgs {
    #[arg(help = "Directories to scan (default: config default_dirs)")]
    pub(crate) dirs: Vec<PathBuf>,
    #[arg(long, help = "Enable only this named conflict pattern")]
    pub(crate) pattern: Option<String>,
    #[arg(long, help = "Do not read or write the analysis cache")]
    pub(crate) no_cache: bool,
    #[arg(long, help = "Recompute cached analysis results")]
    pub(crate) refresh: bool,
    #[arg(long, help = "Show live scan progress")]
    pub(crate) progress: bool,
    #[arg(long, help = "Hide live scan progress")]
    pub(crate) no_progress: bool,
}

#[derive(Args)]
pub(crate) struct ResolveArgs {
    #[arg(help = "Directories to scan (default: config default_dirs)")]
    pub(crate) dirs: Vec<PathBuf>,
    #[arg(long, help = "Enable only this named conflict pattern")]
    pub(crate) pattern: Option<String>,
    #[arg(
        long,
        value_parser = ["base", "copy", "newest", "bigger", "recommended"],
        conflicts_with_all = ["wait_for_scan", "wait_for_analysis"],
        help = "Resolve conflicts automatically using this policy"
    )]
    pub(crate) auto: Option<String>,
    #[arg(long, help = "Preview actions without changing files or writing cache")]
    pub(crate) dry_run: bool,
    #[arg(long, help = "Do not read or write the analysis cache")]
    pub(crate) no_cache: bool,
    #[arg(long, help = "Recompute cached analysis results")]
    pub(crate) refresh: bool,
    #[arg(long, help = "Show live scan progress")]
    pub(crate) progress: bool,
    #[arg(long, help = "Hide live scan progress")]
    pub(crate) no_progress: bool,
    #[arg(
        long,
        conflicts_with = "wait_for_analysis",
        help = "Wait for scanning to finish before interactive prompts"
    )]
    pub(crate) wait_for_scan: bool,
    #[arg(
        long,
        conflicts_with = "wait_for_scan",
        help = "Wait for scanning and all conflict analyses before prompting"
    )]
    pub(crate) wait_for_analysis: bool,
    #[arg(
        long,
        conflicts_with = "auto",
        help = "Use the full-screen TUI (requires a terminal)"
    )]
    pub(crate) tui: bool,
}
