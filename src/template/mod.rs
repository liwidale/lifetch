pub mod bar;

use std::collections::BTreeMap;

use crate::config::schema::{BarConfig, ColorConfig};
use crate::render::color::{fg_ansi, parse_color, ColorMode};

pub fn render_template(
    template: &str,
    fields: &BTreeMap<String, String>,
    percent: Option<f64>,
    bar_cfg: &BarConfig,
    colors: &ColorConfig,
    mode: ColorMode,
) -> String {
    let expanded_conds = eval_conditionals(template, fields);
    let mut out = String::with_capacity(expanded_conds.len() + 32);
    let bytes = expanded_conds.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(rel_end) = expanded_conds[i + 1..].find('}') {
                let end = i + 1 + rel_end;
                let token = &expanded_conds[i + 1..end];
                if let Some(rendered) = eval_token(token, fields, percent, bar_cfg, colors, mode) {
                    out.push_str(&rendered);
                    i = end + 1;
                    continue;
                }
            }
        }
        let ch = expanded_conds[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn eval_conditionals(input: &str, fields: &BTreeMap<String, String>) -> String {
    let mut current = input.to_string();
    // Resolve innermost `{?key}...{/}` blocks first so nested conditionals work cleanly.
    for _ in 0..16 {
        let Some(open_pos) = current.rfind("{?") else {
            break;
        };
        let Some(key_end_rel) = current[open_pos + 2..].find('}') else {
            break;
        };
        let key_end = open_pos + 2 + key_end_rel;
        let key = current[open_pos + 2..key_end].trim();
        let Some(close_rel) = current[key_end + 1..].find("{/}") else {
            break;
        };
        let close_pos = key_end + 1 + close_rel;
        let body = &current[key_end + 1..close_pos];
        let truthy = fields
            .get(key)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false);

        let replacement = if truthy { body } else { "" };
        let mut next = String::with_capacity(current.len());
        next.push_str(&current[..open_pos]);
        next.push_str(replacement);
        next.push_str(&current[close_pos + 3..]);
        current = next;
    }
    current
}

fn eval_token(
    token: &str,
    fields: &BTreeMap<String, String>,
    percent: Option<f64>,
    bar_cfg: &BarConfig,
    colors: &ColorConfig,
    mode: ColorMode,
) -> Option<String> {
    if token == "b" {
        return Some(if mode == ColorMode::None {
            String::new()
        } else {
            "\x1b[1m".into()
        });
    }
    if token == "/b" || token == "/c" || token == "/dim" || token == "/" {
        return Some(if mode == ColorMode::None {
            String::new()
        } else {
            "\x1b[0m".into()
        });
    }
    if token == "dim" {
        return Some(if mode == ColorMode::None {
            String::new()
        } else {
            "\x1b[2m".into()
        });
    }
    if let Some(color_name) = token.strip_prefix("c:") {
        if mode == ColorMode::None {
            return Some(String::new());
        }
        let rgb = match color_name {
            "primary" => parse_color(&colors.primary),
            "secondary" => parse_color(&colors.secondary),
            "accent" => parse_color(&colors.accent),
            "label" => parse_color(&colors.label),
            "value" => parse_color(&colors.value),
            "muted" => parse_color(&colors.muted),
            "ok" => parse_color(&colors.ok),
            "warn" => parse_color(&colors.warn),
            "crit" => parse_color(&colors.crit),
            other => parse_color(other),
        };
        return Some(fg_ansi(rgb, mode));
    }

    if token == "bar" || token.starts_with("bar:") {
        let pct = percent.or_else(|| fields.get("percent").and_then(|s| s.parse::<f64>().ok()));
        let Some(p) = pct else {
            return Some(String::new());
        };
        let parts: Vec<&str> = token.split(':').collect();
        let width_override = parts.get(1).and_then(|w| w.parse::<usize>().ok());
        let style_override = parts.get(2).copied();
        return Some(bar::render_bar(
            p,
            bar_cfg,
            colors,
            mode,
            width_override,
            style_override,
        ));
    }

    if token.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Some(fields.get(token).cloned().unwrap_or_default());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::color::strip_ansi;

    #[test]
    fn interpolates_variables_and_conditionals() {
        let mut fields = BTreeMap::new();
        fields.insert("name".into(), "Ryzen 7".into());
        fields.insert("freq".into(), "4.20".into());
        fields.insert("empty".into(), "".into());

        let out = render_template(
            "{name}{?freq} @ {freq} GHz{/}{?empty} hidden{/}{?missing} nope{/}",
            &fields,
            None,
            &BarConfig::default(),
            &ColorConfig::default(),
            ColorMode::None,
        );
        assert_eq!(out, "Ryzen 7 @ 4.20 GHz");
    }

    #[test]
    fn renders_inline_colors_and_bar() {
        let mut fields = BTreeMap::new();
        fields.insert("used".into(), "8".into());
        let bar_cfg = BarConfig {
            width: 5,
            style: "ascii".into(),
            ..BarConfig::default()
        };
        let out = render_template(
            "{c:accent}{used}G{/c} {bar}",
            &fields,
            Some(60.0),
            &bar_cfg,
            &ColorConfig::default(),
            ColorMode::TrueColor,
        );
        assert_eq!(strip_ansi(&out), "8G ###--");
    }
}
