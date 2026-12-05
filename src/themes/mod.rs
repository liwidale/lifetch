pub mod presets;

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::paths;
use crate::config::schema::{Config, ThemeBundle};

pub fn list_all_themes() -> Vec<(ThemeBundle, bool)> {
    let mut list: Vec<(ThemeBundle, bool)> = presets::builtin_themes()
        .into_iter()
        .map(|t| (t, true))
        .collect();

    let user_dir = paths::user_themes_dir();
    if let Ok(entries) = fs::read_dir(&user_dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("toml") {
                continue;
            }
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(bundle) = toml::from_str::<ThemeBundle>(&raw) {
                    if let Some(existing) = list
                        .iter_mut()
                        .find(|(t, _)| t.name.eq_ignore_ascii_case(&bundle.name))
                    {
                        *existing = (bundle, false);
                    } else {
                        list.push((bundle, false));
                    }
                }
            }
        }
    }
    list
}

pub fn find_theme(name: &str) -> Option<ThemeBundle> {
    list_all_themes()
        .into_iter()
        .find(|(t, _)| t.name.eq_ignore_ascii_case(name))
        .map(|(t, _)| t)
}

pub fn export_theme(
    config: &Config,
    target: &Path,
    name_override: Option<&str>,
) -> Result<(), String> {
    let theme_name = name_override
        .map(|s| s.to_string())
        .unwrap_or_else(|| config.general.theme.clone());

    let embedded_art = if let Some(path) = config.logo.source.strip_prefix("file:") {
        fs::read_to_string(path)
            .ok()
            .filter(|s| s.len() <= 32 * 1024)
    } else {
        None
    };

    let bundle = ThemeBundle {
        name: theme_name,
        description: "Exported lifetch theme bundle".to_string(),
        colors: config.colors.clone(),
        logo: config.logo.clone(),
        layout: config.layout.clone(),
        bar: config.bar.clone(),
        icon_pack: Some(config.general.icon_pack.clone()),
        sections: Some(config.sections.clone()),
        embedded_logo_art: embedded_art,
    };

    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!(
                    "could not create directory '{}' ({e}) — check folder permissions",
                    parent.display()
                )
            })?;
        }
    }

    let serialized = toml::to_string_pretty(&bundle)
        .map_err(|e| format!("could not serialize theme bundle ({e}) — report this issue"))?;
    fs::write(target, serialized).map_err(|e| {
        format!(
            "could not write theme bundle to '{}' ({e}) — check file permissions",
            target.display()
        )
    })
}

pub fn import_theme(source: &Path) -> Result<(ThemeBundle, PathBuf), String> {
    import_theme_into(source, &paths::user_themes_dir())
}

pub fn import_theme_into(source: &Path, dest_dir: &Path) -> Result<(ThemeBundle, PathBuf), String> {
    let raw = fs::read_to_string(source).map_err(|e| {
        format!(
            "could not read theme file '{}' ({e}) — verify the path exists",
            source.display()
        )
    })?;

    let bundle: ThemeBundle = toml::from_str(&raw).map_err(|e| {
        format!(
            "invalid theme bundle format in '{}' ({e}) — ensure it was created by `lifetch theme export`",
            source.display()
        )
    })?;

    if bundle.name.trim().is_empty() {
        return Err("theme bundle is missing a valid `name` field — add a name and retry".into());
    }

    fs::create_dir_all(dest_dir).map_err(|e| {
        format!(
            "could not create themes directory '{}' ({e}) — check permissions",
            dest_dir.display()
        )
    })?;

    let safe_name: String = bundle
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let dest = dest_dir.join(format!("{safe_name}.toml"));
    let normalized = toml::to_string_pretty(&bundle)
        .map_err(|e| format!("could not serialize theme bundle ({e}) — report this issue"))?;
    fs::write(&dest, normalized).map_err(|e| {
        format!(
            "could not install theme to '{}' ({e}) — check folder permissions",
            dest.display()
        )
    })?;

    Ok((bundle, dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_export_and_import_round_trip() {
        let dir = std::env::temp_dir().join("lifetch_test_theme_rt");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let bundle_file = dir.join("custom.lifetch-theme.toml");
        let themes_dir = dir.join("installed");
        let cfg = Config::default();

        export_theme(&cfg, &bundle_file, Some("my-custom")).expect("export");
        let (loaded, installed_path) =
            import_theme_into(&bundle_file, &themes_dir).expect("import");

        assert_eq!(loaded.name, "my-custom");
        assert!(installed_path.is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
