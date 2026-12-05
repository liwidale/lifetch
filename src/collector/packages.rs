use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::Path;

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

use crate::collector::ModuleData;
use crate::config::paths;

pub fn collect_packages() -> Option<ModuleData> {
    let scoop = count_scoop();
    let choco = count_chocolatey();
    let winget = count_installed_apps();

    let mut parts = Vec::new();
    if winget > 0 {
        parts.push(format!("{winget} (winget/apps)"));
    }
    if scoop > 0 {
        parts.push(format!("{scoop} (scoop)"));
    }
    if choco > 0 {
        parts.push(format!("{choco} (choco)"));
    }

    if parts.is_empty() {
        return None;
    }

    let total = winget + scoop + choco;
    let mut fields = BTreeMap::new();
    fields.insert("summary".into(), parts.join(", "));
    fields.insert("total".into(), total.to_string());
    fields.insert("winget".into(), winget.to_string());
    fields.insert("scoop".into(), scoop.to_string());
    fields.insert("choco".into(), choco.to_string());

    Some(ModuleData::new("packages", "Packages", "{summary}", fields))
}

pub fn count_scoop() -> usize {
    let mut total = 0usize;
    let user_apps = paths::home_dir().join("scoop").join("apps");
    total += count_subdirs(&user_apps, &["scoop"]);

    if let Ok(pd) = env::var("ProgramData") {
        let global_apps = Path::new(&pd).join("scoop").join("apps");
        total += count_subdirs(&global_apps, &["scoop"]);
    }
    total
}

pub fn count_chocolatey() -> usize {
    let base = env::var("ChocolateyInstall")
        .map(|p| Path::new(&p).join("lib"))
        .unwrap_or_else(|_| {
            let pd = env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_string());
            Path::new(&pd).join("chocolatey").join("lib")
        });
    count_subdirs(&base, &[])
}

fn count_subdirs(dir: &Path, exclude: &[&str]) -> usize {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            !exclude.iter().any(|ex| *ex == name)
        })
        .count()
}

fn count_installed_apps() -> usize {
    let mut seen = HashSet::new();
    let paths_to_scan = [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
        ),
    ];

    for (root, subkey) in paths_to_scan {
        let hive = RegKey::predef(root);
        let Ok(key) = hive.open_subkey(subkey) else {
            continue;
        };
        for name in key.enum_keys().filter_map(|k| k.ok()) {
            let Ok(entry) = key.open_subkey(&name) else {
                continue;
            };
            let is_sys: u32 = entry.get_value("SystemComponent").unwrap_or(0);
            if is_sys == 1 {
                continue;
            }
            if let Ok(display) = entry.get_value::<String, _>("DisplayName") {
                let trimmed = display.trim();
                if !trimmed.is_empty() {
                    seen.insert(trimmed.to_string());
                }
            }
        }
    }
    seen.len()
}
