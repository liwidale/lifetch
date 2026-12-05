mod cache;
mod cli;
mod collector;
mod config;
mod diagnostics;
mod graphics;
mod render;
mod template;
mod themes;
mod tui;

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use windows::Win32::System::Console::{
    GetConsoleMode, GetStdHandle, SetConsoleMode, SetConsoleOutputCP, CONSOLE_MODE,
    ENABLE_VIRTUAL_TERMINAL_PROCESSING, STD_OUTPUT_HANDLE,
};

use crate::cli::{Cli, Commands, ExportFormat, ListTarget, ThemeAction};
use crate::collector::{collect_all, BUILTIN_MODULES};
use crate::config::{apply_theme_bundle, default_commented_toml, load_config, paths, save_config};
use crate::diagnostics::{bench, doctor};
use crate::graphics::builtins::BUILTIN_LOGOS;
use crate::render::color::ColorMode;
use crate::render::export::{export_html, export_svg};
use crate::render::render_fetch;
use crate::themes::{export_theme, find_theme, import_theme, list_all_themes};

fn main() -> ExitCode {
    let vt_enabled = init_windows_console();
    let cli = Cli::parse();

    match run(cli, vt_enabled) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn init_windows_console() -> bool {
    unsafe {
        let _ = SetConsoleOutputCP(65001);
        let Ok(handle) = GetStdHandle(STD_OUTPUT_HANDLE) else {
            return false;
        };
        let mut mode = CONSOLE_MODE(0);
        if GetConsoleMode(handle, &mut mode).is_err() {
            return false;
        }
        let next = CONSOLE_MODE(mode.0 | ENABLE_VIRTUAL_TERMINAL_PROCESSING.0);
        SetConsoleMode(handle, next).is_ok()
    }
}

fn run(cli: Cli, vt_enabled: bool) -> Result<(), String> {
    if cli.doctor {
        let path = paths::resolve_config_path(cli.config.as_deref());
        let exists = path.is_file();
        let err = load_config(cli.config.as_deref()).err();
        doctor::run_doctor(&path, exists, err.as_deref(), vt_enabled);
        return Ok(());
    }

    if let Some(cmd) = &cli.command {
        match cmd {
            Commands::Init { force } => return handle_init(*force),
            Commands::List { target } => {
                handle_list(*target);
                return Ok(());
            }
            Commands::Theme { action } => return handle_theme(action, cli.config.as_deref()),
            Commands::Ui => {
                let (mut cfg, cfg_path, _) = load_config(cli.config.as_deref())?;
                apply_cli_overrides(&mut cfg, &cli)?;
                let collected = collect_all(&cfg, cli.fresh);
                return tui::run_tui(cfg, cfg_path, collected);
            }
        }
    }

    let (mut cfg, _, _) = load_config(cli.config.as_deref())?;
    let embedded_art = apply_cli_overrides(&mut cfg, &cli)?;
    let collected = collect_all(&cfg, cli.fresh);

    if cli.json {
        let payload = serde_json::to_string_pretty(&collected)
            .map_err(|e| format!("could not serialize JSON output ({e})"))?;
        println!("{payload}");
        return Ok(());
    }

    let t_render = Instant::now();
    let allow_sixel = cli.export.is_none();
    let rendered = render_fetch(&cfg, &collected, embedded_art.as_deref(), allow_sixel);
    let render_ms = t_render.elapsed().as_secs_f64() * 1000.0;

    if let Some(fmt) = cli.export {
        let title = format!("{}@{}", collected.username, collected.hostname);
        let (content, default_name) = match fmt {
            ExportFormat::Svg => (export_svg(&rendered.lines, &title), "lifetch.svg"),
            ExportFormat::Html => (export_html(&rendered.lines, &title), "lifetch.html"),
        };
        let out_path = cli.out.unwrap_or_else(|| PathBuf::from(default_name));
        fs::write(&out_path, content).map_err(|e| {
            format!(
                "could not write export to '{}' ({e}) — check path permissions",
                out_path.display()
            )
        })?;
        println!("Exported card to {}", out_path.display());
        return Ok(());
    }

    if cli.bench {
        let mode = ColorMode::resolve(&cfg.general.color_mode);
        bench::print_bench(&collected, render_ms, mode);
        return Ok(());
    }

    let should_clear = if cli.no_clear {
        false
    } else if cli.clear {
        true
    } else {
        cfg.general.clear_screen
    };

    if should_clear && io::stdout().is_terminal() {
        let mut out = io::stdout().lock();
        let _ = write!(out, "\x1b[2J\x1b[3J\x1b[H");
        let _ = out.flush();
    }

    println!("{}", rendered.text);
    Ok(())
}

fn apply_cli_overrides(
    cfg: &mut config::schema::Config,
    cli: &Cli,
) -> Result<Option<String>, String> {
    let mut embedded_art = None;

    if let Some(theme_name) = &cli.theme {
        let bundle = find_theme(theme_name).ok_or_else(|| {
            format!(
                "theme '{theme_name}' was not found — run `lifetch list themes` to see available themes"
            )
        })?;
        embedded_art = bundle.embedded_logo_art.clone();
        apply_theme_bundle(cfg, &bundle, bundle.sections.is_some());
    } else if let Some(bundle) = find_theme(&cfg.general.theme) {
        embedded_art = bundle.embedded_logo_art;
    }

    if let Some(logo) = &cli.logo {
        cfg.logo.source = logo.clone();
        embedded_art = None;
    }
    if let Some(pos) = &cli.logo_pos {
        cfg.logo.position = pos.clone();
    }
    if let Some(icons) = &cli.icons {
        cfg.general.icon_pack = icons.clone();
    }
    Ok(embedded_art)
}

fn handle_init(force: bool) -> Result<(), String> {
    let path = paths::default_config_path();
    if path.is_file() && !force {
        return Err(format!(
            "configuration already exists at '{}' — pass `--force` to overwrite",
            path.display()
        ));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "could not create config directory '{}' ({e}) — check folder permissions",
                parent.display()
            )
        })?;
    }
    fs::write(&path, default_commented_toml()).map_err(|e| {
        format!(
            "could not write configuration to '{}' ({e}) — check file permissions",
            path.display()
        )
    })?;
    println!("Created configuration at {}", path.display());
    Ok(())
}

fn handle_list(target: ListTarget) {
    match target {
        ListTarget::Modules => {
            println!("{:<14} {:<10} {}", "Module", "Category", "Description");
            println!("──────────────────────────────────────────────────────────────────────");
            for m in BUILTIN_MODULES {
                println!("{:<14} {:<10} {}", m.id, m.category, m.description);
            }
        }
        ListTarget::Themes => {
            println!("{:<20} {:<10} {}", "Theme", "Source", "Description");
            println!("──────────────────────────────────────────────────────────────────────");
            for (t, builtin) in list_all_themes() {
                let src = if builtin { "built-in" } else { "user" };
                println!("{:<20} {:<10} {}", t.name, src, t.description);
            }
        }
        ListTarget::Logos => {
            println!("{:<18} {}", "Logo", "Description");
            println!("──────────────────────────────────────────────────────────");
            for (id, desc, _) in BUILTIN_LOGOS {
                println!("{:<18} {}", id, desc);
            }
        }
    }
}

fn handle_theme(
    action: &ThemeAction,
    explicit_cfg: Option<&std::path::Path>,
) -> Result<(), String> {
    match action {
        ThemeAction::List => {
            handle_list(ListTarget::Themes);
            Ok(())
        }
        ThemeAction::Apply { name } => {
            let bundle = find_theme(name).ok_or_else(|| {
                format!(
                    "theme '{name}' was not found — run `lifetch theme list` to see available themes"
                )
            })?;
            let (mut cfg, cfg_path, _) = load_config(explicit_cfg)?;
            apply_theme_bundle(&mut cfg, &bundle, bundle.sections.is_some());
            save_config(&cfg_path, &cfg)?;
            println!("Applied theme '{}' to {}", bundle.name, cfg_path.display());
            Ok(())
        }
        ThemeAction::Export { path, name } => {
            let (cfg, _, _) = load_config(explicit_cfg)?;
            export_theme(&cfg, path, name.as_deref())?;
            println!("Exported theme bundle to {}", path.display());
            Ok(())
        }
        ThemeAction::Import { path, apply } => {
            let (bundle, dest) = import_theme(path)?;
            println!("Imported theme '{}' into {}", bundle.name, dest.display());
            if *apply {
                let (mut cfg, cfg_path, _) = load_config(explicit_cfg)?;
                apply_theme_bundle(&mut cfg, &bundle, bundle.sections.is_some());
                save_config(&cfg_path, &cfg)?;
                println!("Applied theme '{}' to {}", bundle.name, cfg_path.display());
            }
            Ok(())
        }
    }
}
