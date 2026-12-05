use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use chrono::{Datelike, Local, NaiveDate};

use crate::collector::http::http_get;
use crate::collector::ModuleData;
use crate::config::schema::ModulesOptions;

pub fn collect_weather(opts: &ModulesOptions, timeout_ms: u64) -> Option<ModuleData> {
    let city = opts.weather_city.trim().replace(' ', "+");
    let url = if city.is_empty() {
        "https://wttr.in/?format=j1".to_string()
    } else {
        format!("https://wttr.in/{city}?format=j1")
    };

    let body = http_get(&url, timeout_ms as i32)?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    let current = json.get("current_condition")?.get(0)?;
    let use_f = opts.weather_units.eq_ignore_ascii_case("F");
    let temp = if use_f {
        format!("{}°F", current.get("temp_F")?.as_str()?)
    } else {
        format!("{}°C", current.get("temp_C")?.as_str()?)
    };
    let desc = current
        .get("weatherDesc")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let humidity = current
        .get("humidity")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let area = json
        .get("nearest_area")
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("areaName"))
        .and_then(|v| v.get(0))
        .and_then(|v| v.get("value"))
        .and_then(|v| v.as_str())
        .unwrap_or(&opts.weather_city)
        .to_string();

    let mut fields = BTreeMap::new();
    fields.insert("temp".into(), temp);
    fields.insert("condition".into(), desc);
    fields.insert("humidity".into(), humidity);
    fields.insert("city".into(), area);

    Some(ModuleData::new(
        "weather",
        "Weather",
        "{temp}{?condition}, {condition}{/}{?city} ({city}){/}",
        fields,
    ))
}

pub fn collect_quote(opts: &ModulesOptions) -> Option<ModuleData> {
    let chosen = if !opts.custom_quote.trim().is_empty() {
        opts.custom_quote.trim().to_string()
    } else if !opts.quotes.is_empty() {
        let today = Local::now().ordinal() as usize;
        opts.quotes[today % opts.quotes.len()].clone()
    } else {
        return None;
    };
    let mut fields = BTreeMap::new();
    fields.insert("text".into(), chosen);
    Some(ModuleData::new("quote", "Quote", "{text}", fields))
}

pub fn collect_countdown(opts: &ModulesOptions) -> Option<ModuleData> {
    let target = NaiveDate::parse_from_str(opts.countdown_target.trim(), "%Y-%m-%d").ok()?;
    let today = Local::now().date_naive();
    let diff = (target - today).num_days();
    let summary = if diff > 0 {
        format!("{diff} days until {}", opts.countdown_label)
    } else if diff == 0 {
        format!("Today: {}", opts.countdown_label)
    } else {
        format!("{} days since {}", -diff, opts.countdown_label)
    };

    let mut fields = BTreeMap::new();
    fields.insert("label".into(), opts.countdown_label.clone());
    fields.insert("target".into(), opts.countdown_target.clone());
    fields.insert("days".into(), diff.to_string());
    fields.insert("summary".into(), summary);

    Some(ModuleData::new(
        "countdown",
        "Countdown",
        "{summary}",
        fields,
    ))
}

pub fn collect_git() -> Option<ModuleData> {
    let cwd = env::current_dir().ok()?;
    let repo_root = find_git_root(cwd)?;
    let repo_name = repo_root
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "repo".into());

    let head_path = repo_root.join(".git").join("HEAD");
    let head = fs::read_to_string(&head_path).ok()?;
    let branch = if let Some(r) = head.trim().strip_prefix("ref: refs/heads/") {
        r.to_string()
    } else {
        head.trim().chars().take(7).collect()
    };

    let dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&repo_root)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .filter(|l| !l.trim().is_empty())
                .count()
        })
        .unwrap_or(0);

    let status = if dirty > 0 {
        format!("{dirty} modified")
    } else {
        "clean".to_string()
    };

    let mut fields = BTreeMap::new();
    fields.insert("repo".into(), repo_name);
    fields.insert("branch".into(), branch);
    fields.insert("dirty".into(), dirty.to_string());
    fields.insert("status".into(), status);

    Some(ModuleData::new(
        "git",
        "Git",
        "{repo} ({branch}, {status})",
        fields,
    ))
}

fn find_git_root(mut dir: PathBuf) -> Option<PathBuf> {
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}
