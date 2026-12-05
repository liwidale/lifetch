use std::path::Path;
use std::process::Command;

use crate::collector::core::{collect_os, detect_terminal_name, supports_sixel};
use crate::collector::net_dev::{docker_pipe_running, list_wsl_distros};
use crate::collector::packages::{count_chocolatey, count_scoop};
use crate::collector::sensors::nvml_available;
use crate::config::paths;
use crate::render::color::{
    detect_terminal_color_mode, parse_color, style_bold_fg, style_fg, windows_accent_color,
    ColorMode,
};

pub fn run_doctor(
    config_path: &Path,
    config_exists: bool,
    config_err: Option<&str>,
    vt_enabled: bool,
) {
    let mode = detect_terminal_color_mode();
    let accent = parse_color("windows");
    let ok = parse_color("#34D399");
    let warn = parse_color("#FBBF24");
    let muted = parse_color("#9CA3AF");

    println!("{}", style_bold_fg("lifetch doctor", accent, mode));
    println!(
        "{}",
        style_fg(
            "────────────────────────────────────────────────────────",
            muted,
            mode
        )
    );

    let os_desc = collect_os()
        .and_then(|d| {
            let name = d.fields.get("name")?.clone();
            let build = d.fields.get("build").cloned().unwrap_or_default();
            Some(format!("{name} (Build {build})"))
        })
        .unwrap_or_else(|| "Windows".into());

    let terminal = detect_terminal_name();
    let sixel = supports_sixel();
    let dwm = windows_accent_color().to_hex();

    row("OS", &os_desc, ok, mode);
    row("Terminal", &terminal, ok, mode);
    row(
        "VT processing",
        if vt_enabled { "Enabled" } else { "Fallback" },
        if vt_enabled { ok } else { warn },
        mode,
    );
    row("Color mode", &format!("{mode:?}"), ok, mode);
    row(
        "Sixel graphics",
        if sixel {
            "Supported"
        } else {
            "Half-block fallback"
        },
        if sixel { ok } else { muted },
        mode,
    );
    row("Windows accent", &dwm, accent, mode);

    let cfg_status = match config_err {
        Some(err) => format!("Invalid ({err})"),
        None if config_exists => format!("Valid ({})", config_path.display()),
        None => format!("Using defaults ({} not created yet)", config_path.display()),
    };
    row(
        "Configuration",
        &cfg_status,
        if config_err.is_some() { warn } else { ok },
        mode,
    );
    row(
        "Themes dir",
        &paths::user_themes_dir().display().to_string(),
        muted,
        mode,
    );
    row(
        "Cache dir",
        &paths::cache_dir().display().to_string(),
        muted,
        mode,
    );

    println!();
    println!("{}", style_bold_fg("Optional probes", accent, mode));
    let nvml = nvml_available();
    let wsl = list_wsl_distros();
    let scoop = count_scoop();
    let choco = count_chocolatey();
    let docker = docker_pipe_running();
    let git = Command::new("git")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    row(
        "NVML (NVIDIA)",
        if nvml { "Available" } else { "Not detected" },
        if nvml { ok } else { muted },
        mode,
    );
    row(
        "WSL distros",
        &if wsl.is_empty() {
            "None".into()
        } else {
            wsl.join(", ")
        },
        if !wsl.is_empty() { ok } else { muted },
        mode,
    );
    row(
        "Scoop apps",
        &scoop.to_string(),
        if scoop > 0 { ok } else { muted },
        mode,
    );
    row(
        "Chocolatey",
        &choco.to_string(),
        if choco > 0 { ok } else { muted },
        mode,
    );
    row(
        "Docker pipe",
        if docker { "Running" } else { "Not running" },
        if docker { ok } else { muted },
        mode,
    );
    row(
        "Git CLI",
        if git { "Available" } else { "Not found" },
        if git { ok } else { muted },
        mode,
    );
}

fn row(label: &str, value: &str, color: crate::render::color::Rgb, mode: ColorMode) {
    println!("  {:<16} {}", label, style_fg(value, color, mode));
}
