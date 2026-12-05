use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::process::Command;

use regex::Regex;

use crate::collector::ModuleData;
use crate::config::schema::CustomModuleConfig;

pub fn collect_custom(spec: &CustomModuleConfig) -> Option<ModuleData> {
    let raw = match spec.source.to_ascii_lowercase().as_str() {
        "env" => {
            let var = spec.env_var.as_deref()?;
            env::var(var).ok()?
        }
        "file" => {
            let path = spec.file_path.as_deref()?;
            fs::read_to_string(path).ok()?
        }
        _ => {
            let cmd = spec.command.as_deref()?;
            run_custom_command(&spec.shell, cmd)?
        }
    };

    let mut value = raw.trim().to_string();
    if let Some(jpath) = &spec.json_path {
        if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&value) {
            if let Some(extracted) = extract_json_path(&parsed, jpath) {
                value = extracted;
            }
        }
    }

    if let Some(pattern) = &spec.regex {
        if let Ok(re) = Regex::new(pattern) {
            if let Some(caps) = re.captures(&value) {
                if let Some(m) = caps.get(1).or_else(|| caps.get(0)) {
                    value = m.as_str().trim().to_string();
                }
            }
        }
    }

    if value.is_empty() {
        return None;
    }

    let first_line = value.lines().next().unwrap_or("").trim().to_string();
    let mut fields = BTreeMap::new();
    fields.insert("value".into(), first_line);
    fields.insert("raw".into(), value);

    let fmt = spec.format.as_deref().unwrap_or("{value}");
    Some(ModuleData::new(
        &format!("custom:{}", spec.id),
        &spec.label,
        fmt,
        fields,
    ))
}

fn run_custom_command(shell: &str, cmd: &str) -> Option<String> {
    let output = match shell.to_ascii_lowercase().as_str() {
        "powershell" => Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
            .output()
            .ok()?,
        "pwsh" => Command::new("pwsh")
            .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
            .output()
            .ok()?,
        "direct" => {
            let mut parts = cmd.split_whitespace();
            let exe = parts.next()?;
            Command::new(exe).args(parts).output().ok()?
        }
        _ => Command::new("cmd").args(["/C", cmd]).output().ok()?,
    };
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

fn extract_json_path(val: &serde_json::Value, path: &str) -> Option<String> {
    let mut current = val;
    for seg in path.split('.') {
        if let Ok(idx) = seg.parse::<usize>() {
            current = current.get(idx)?;
        } else {
            current = current.get(seg)?;
        }
    }
    match current {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Null => None,
        other => Some(other.to_string()),
    }
}
