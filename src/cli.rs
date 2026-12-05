use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "lifetch",
    version,
    about = "Customizable Windows-native system information fetch tool"
)]
pub struct Cli {
    #[arg(
        short,
        long,
        value_name = "PATH",
        help = "Path to a custom TOML configuration file"
    )]
    pub config: Option<PathBuf>,

    #[arg(
        long,
        alias = "preset",
        value_name = "NAME",
        help = "Override active theme or preset for this run"
    )]
    pub theme: Option<String>,

    #[arg(
        long,
        value_name = "SOURCE",
        help = "Override logo (builtin:<name>, file:<path>, image:<path> or none)"
    )]
    pub logo: Option<String>,

    #[arg(
        long,
        value_name = "POS",
        help = "Override logo position (left, right, top or none)"
    )]
    pub logo_pos: Option<String>,

    #[arg(
        long,
        value_name = "PACK",
        help = "Override icon pack (unicode, nerd, emoji, ascii or none)"
    )]
    pub icons: Option<String>,

    #[arg(
        long,
        alias = "no-cache",
        help = "Bypass disk cache and refresh all modules"
    )]
    pub fresh: bool,

    #[arg(
        long,
        conflicts_with = "no_clear",
        help = "Clear the terminal screen before printing"
    )]
    pub clear: bool,

    #[arg(
        long,
        conflicts_with = "clear",
        help = "Do not clear the terminal screen before printing"
    )]
    pub no_clear: bool,

    #[arg(long, help = "Print collected system data as JSON")]
    pub json: bool,

    #[arg(
        long,
        value_enum,
        value_name = "FORMAT",
        help = "Export rendered card to SVG or HTML"
    )]
    pub export: Option<ExportFormat>,

    #[arg(long, value_name = "PATH", help = "Output file path for --export")]
    pub out: Option<PathBuf>,

    #[arg(long, help = "Print per-module collection latency breakdown")]
    pub bench: bool,

    #[arg(long, help = "Run environment, terminal and configuration diagnostics")]
    pub doctor: bool,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ExportFormat {
    Svg,
    Html,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    #[command(about = "Launch interactive split-screen TUI configurator")]
    Ui,

    #[command(about = "Generate a default configuration file at ~/.config/lifetch/config.toml")]
    Init {
        #[arg(long, help = "Overwrite existing configuration file")]
        force: bool,
    },

    #[command(about = "List available modules, themes or built-in logos")]
    List {
        #[arg(value_enum)]
        target: ListTarget,
    },

    #[command(about = "Manage, export and import portable theme bundles")]
    Theme {
        #[command(subcommand)]
        action: ThemeAction,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ListTarget {
    Modules,
    Themes,
    Logos,
}

#[derive(Debug, Subcommand)]
pub enum ThemeAction {
    #[command(about = "List all built-in and installed user themes")]
    List,

    #[command(about = "Apply a theme and save it to your configuration")]
    Apply {
        #[arg(value_name = "NAME")]
        name: String,
    },

    #[command(about = "Export current configuration styling into a shareable theme bundle")]
    Export {
        #[arg(value_name = "PATH")]
        path: PathBuf,
        #[arg(long, value_name = "NAME", help = "Custom name for the exported theme")]
        name: Option<String>,
    },

    #[command(about = "Validate and install a shared theme bundle")]
    Import {
        #[arg(value_name = "PATH")]
        path: PathBuf,
        #[arg(long, help = "Apply the imported theme immediately")]
        apply: bool,
    },
}
