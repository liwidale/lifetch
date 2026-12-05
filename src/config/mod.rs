pub mod paths;
pub mod schema;

use std::fs;
use std::path::{Path, PathBuf};

use schema::{Config, ThemeBundle};

pub fn load_config(explicit: Option<&Path>) -> Result<(Config, PathBuf, bool), String> {
    let path = paths::resolve_config_path(explicit);
    if !path.is_file() {
        if explicit.is_some() {
            return Err(format!(
                "configuration file '{}' was not found — check the path or run `lifetch init`",
                path.display()
            ));
        }
        return Ok((Config::default(), path, false));
    }

    let raw = fs::read_to_string(&path).map_err(|e| {
        format!(
            "could not read configuration at '{}' ({e}) — check file permissions",
            path.display()
        )
    })?;

    let cfg: Config = toml::from_str(&raw).map_err(|e| {
        format!(
            "invalid TOML in '{}' ({e}) — run `lifetch --doctor` to inspect configuration",
            path.display()
        )
    })?;

    Ok((cfg, path, true))
}

pub fn save_config(path: &Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "could not create config directory '{}' ({e}) — check folder permissions",
                parent.display()
            )
        })?;
    }
    let content = toml::to_string_pretty(config)
        .map_err(|e| format!("could not serialize configuration ({e}) — report this issue"))?;
    fs::write(path, content).map_err(|e| {
        format!(
            "could not write configuration to '{}' ({e}) — check file permissions",
            path.display()
        )
    })
}

pub fn apply_theme_bundle(config: &mut Config, bundle: &ThemeBundle, include_sections: bool) {
    config.general.theme = bundle.name.clone();
    config.colors = bundle.colors.clone();
    config.logo = bundle.logo.clone();
    config.layout = bundle.layout.clone();
    config.bar = bundle.bar.clone();
    if let Some(pack) = &bundle.icon_pack {
        config.general.icon_pack = pack.clone();
    }
    if include_sections {
        if let Some(sections) = &bundle.sections {
            config.sections = sections.clone();
        }
    }
}

pub fn default_commented_toml() -> String {
    r##"[general]
theme = "windows-accent"
icon_pack = "unicode"
color_mode = "auto"
clear_screen = true
default_timeout_ms = 800
network_timeout_ms = 2000
cache_enabled = true

[colors]
primary = "windows"
secondary = "#818CF8"
accent = "windows"
header = "gradient"
label = "windows"
value = "#E5E7EB"
border = "#4B5563"
muted = "#9CA3AF"
gradient = ["#38BDF8", "#818CF8"]
ok = "#34D399"
warn = "#FBBF24"
crit = "#F87171"

[logo]
source = "builtin:win11"
position = "left"
renderer = "auto"
padding_right = 3
align = "top"
color_mode = "gradient"
color = ""
gradient = ["#38BDF8", "#818CF8"]

[layout]
style = "cards"
border = "rounded"
separator = " │ "
key_width = "auto"
gap = 0
show_header = true
header_format = "{user}@{host}"
header_underline = true
color_palette_style = "dots"

[bar]
width = 12
style = "blocks"
show_percent = false
color_by_threshold = true

[modules_config]
weather_city = ""
weather_units = "C"
countdown_label = "New Year"
countdown_target = "2027-01-01"
custom_quote = ""
hide_virtual_disks = true

[[sections]]
title = "System"
modules = [
  "os",
  "host",
  "kernel",
  "uptime",
  "shell",
  "terminal",
  "packages",
  "win_theme",
]

[[sections]]
title = "Hardware"
modules = [
  "cpu",
  "gpu",
  "memory",
  "disk",
  "display",
  "battery",
  "local_ip",
  "colors",
]
"##
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_commented_toml_parses_cleanly() {
        let parsed: Config = toml::from_str(&default_commented_toml()).expect("valid default toml");
        assert_eq!(parsed.general.theme, "windows-accent");
        assert_eq!(parsed.sections.len(), 2);
    }

    #[test]
    fn round_trip_serialization_preserves_fields() {
        let cfg = Config::default();
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: Config = toml::from_str(&serialized).expect("deserialize");
        assert_eq!(parsed.general.icon_pack, cfg.general.icon_pack);
        assert_eq!(parsed.layout.border, cfg.layout.border);
        assert_eq!(parsed.sections.len(), cfg.sections.len());
    }
}
