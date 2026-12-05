pub mod color;
pub mod export;
pub mod icons;

use std::collections::BTreeMap;
use std::io::{self, IsTerminal};

use crate::collector::{CollectStatus, CollectionResult, ModuleData};
use crate::config::schema::{Config, LayoutConfig, ModuleSpec};
use crate::graphics::{load_logo, RenderedLogo};
use crate::render::color::{
    colorize_gradient_line, parse_color, style_bold_fg, style_fg, truncate_ansi, visible_width,
    ColorMode, Rgb,
};
use crate::render::icons::{icon_for, IconPack};
use crate::template::render_template;

#[derive(Debug, Clone)]
pub struct RenderedOutput {
    pub lines: Vec<String>,
    pub text: String,
}

#[derive(Clone, Copy)]
struct BorderChars {
    tl: &'static str,
    tr: &'static str,
    bl: &'static str,
    br: &'static str,
    h: &'static str,
    v: &'static str,
}

fn border_chars(style: &str) -> Option<BorderChars> {
    match style.to_ascii_lowercase().as_str() {
        "none" | "off" => None,
        "sharp" => Some(BorderChars {
            tl: "┌",
            tr: "┐",
            bl: "└",
            br: "┘",
            h: "─",
            v: "│",
        }),
        "double" => Some(BorderChars {
            tl: "╔",
            tr: "╗",
            bl: "╚",
            br: "╝",
            h: "═",
            v: "║",
        }),
        "thick" => Some(BorderChars {
            tl: "┏",
            tr: "┓",
            bl: "┗",
            br: "┛",
            h: "━",
            v: "┃",
        }),
        "ascii" => Some(BorderChars {
            tl: "+",
            tr: "+",
            bl: "+",
            br: "+",
            h: "-",
            v: "|",
        }),
        _ => Some(BorderChars {
            tl: "╭",
            tr: "╮",
            bl: "╰",
            br: "╯",
            h: "─",
            v: "│",
        }),
    }
}

pub fn render_fetch(
    config: &Config,
    collected: &CollectionResult,
    embedded_logo_art: Option<&str>,
    allow_sixel: bool,
) -> RenderedOutput {
    let term_cols = if io::stdout().is_terminal() {
        crossterm::terminal::size().ok().map(|(w, _)| w as usize)
    } else {
        None
    };
    render_fetch_with_width(config, collected, embedded_logo_art, allow_sixel, term_cols)
}

pub fn render_fetch_with_width(
    config: &Config,
    collected: &CollectionResult,
    embedded_logo_art: Option<&str>,
    allow_sixel: bool,
    max_total_cols: Option<usize>,
) -> RenderedOutput {
    let mode = ColorMode::resolve(&config.general.color_mode);
    let icon_pack = IconPack::parse(&config.general.icon_pack);

    let mut logo_cfg = config.logo.clone();
    if !allow_sixel && (logo_cfg.renderer == "auto" || logo_cfg.renderer == "sixel") {
        logo_cfg.renderer = "halfblock".to_string();
    }
    let mut logo = load_logo(&logo_cfg, &config.colors, mode, embedded_logo_art);

    let mut effective_cfg = config.clone();
    if let Some(term_w) = max_total_cols.filter(|&w| w >= 20) {
        if !logo.lines.is_empty() && logo.width > term_w {
            logo.lines = logo
                .lines
                .iter()
                .map(|l| truncate_ansi(l, term_w))
                .collect();
            logo.width = logo
                .lines
                .iter()
                .map(|l| visible_width(l))
                .max()
                .unwrap_or(0);
        }

        let pos = effective_cfg.logo.position.to_ascii_lowercase();
        let side_by_side = (pos == "left" || pos == "right") && !logo.is_empty();
        if side_by_side {
            let needed_logo = logo.width + effective_cfg.logo.padding_right;
            let remaining = term_w.saturating_sub(needed_logo);
            if remaining < 48 {
                // Stack wide logos above info cards so terminal wrapping never breaks borders.
                effective_cfg.logo.position = "top".to_string();
                let cap = effective_cfg
                    .layout
                    .max_width
                    .map(|m| m.min(term_w))
                    .unwrap_or(term_w);
                effective_cfg.layout.max_width = Some(cap);
            } else {
                let cap = effective_cfg
                    .layout
                    .max_width
                    .map(|m| m.min(remaining))
                    .unwrap_or(remaining);
                effective_cfg.layout.max_width = Some(cap);
            }
        } else {
            let cap = effective_cfg
                .layout
                .max_width
                .map(|m| m.min(term_w))
                .unwrap_or(term_w);
            effective_cfg.layout.max_width = Some(cap);
        }
    }

    let info_lines = build_info_lines(&effective_cfg, collected, icon_pack, mode);
    combine_layout(&logo, &info_lines, &effective_cfg)
}

fn build_info_lines(
    config: &Config,
    collected: &CollectionResult,
    icon_pack: IconPack,
    mode: ColorMode,
) -> Vec<String> {
    let mut blocks: Vec<(Option<String>, Option<String>, Vec<String>)> = Vec::new();
    let label_rgb = parse_color(&config.colors.label);
    let value_rgb = parse_color(&config.colors.value);
    let muted_rgb = parse_color(&config.colors.muted);
    let accent_rgb = parse_color(&config.colors.accent);
    let grad_stops: Vec<Rgb> = if !config.colors.gradient.is_empty() {
        config
            .colors
            .gradient
            .iter()
            .map(|s| parse_color(s))
            .collect()
    } else {
        vec![
            parse_color(&config.colors.primary),
            parse_color(&config.colors.secondary),
        ]
    };

    let mut header_lines = Vec::new();
    if config.layout.show_header {
        let mut hdr_fields = BTreeMap::new();
        hdr_fields.insert("user".into(), collected.username.clone());
        hdr_fields.insert("host".into(), collected.hostname.clone());
        let raw_hdr = render_template(
            &config.layout.header_format,
            &hdr_fields,
            None,
            &config.bar,
            &config.colors,
            ColorMode::None,
        );
        let hdr_len = visible_width(&raw_hdr);
        let hdr_spec = config.colors.header.trim();
        let styled_hdr = if !hdr_spec.is_empty() && !hdr_spec.eq_ignore_ascii_case("gradient") {
            let rgb = if hdr_spec.eq_ignore_ascii_case("accent") {
                accent_rgb
            } else {
                parse_color(hdr_spec)
            };
            style_bold_fg(&raw_hdr, rgb, mode)
        } else if !grad_stops.is_empty() && mode != ColorMode::None {
            format!(
                "\x1b[1m{}\x1b[0m",
                colorize_gradient_line(&raw_hdr, &grad_stops, mode)
            )
        } else {
            style_bold_fg(&raw_hdr, accent_rgb, mode)
        };
        header_lines.push(styled_hdr);
        if config.layout.header_underline {
            let line = "─".repeat(hdr_len.max(4));
            header_lines.push(style_fg(&line, muted_rgb, mode));
        }
    }

    let mut prepared_sections: Vec<(Option<String>, Option<String>, Vec<(String, String)>)> =
        Vec::new();
    let mut global_max_key = 0usize;

    for section in &config.sections {
        let mut rows: Vec<(String, String)> = Vec::new();
        for entry in &section.modules {
            let spec = entry.to_spec();
            if !spec.enabled {
                continue;
            }
            if spec.module_type == "colors" {
                let palette = render_color_palette(&config.layout.color_palette_style, mode);
                if !palette.is_empty() {
                    rows.push((String::new(), palette));
                }
                continue;
            }
            let Some(collected_mod) = collected.modules.get(&spec.module_type) else {
                continue;
            };
            if collected_mod.status != CollectStatus::Ok
                && collected_mod.cache_status != crate::collector::CacheStatus::StaleFallback
            {
                continue;
            }
            let Some(data) = &collected_mod.data else {
                continue;
            };
            render_module_rows(
                data, &spec, config, icon_pack, mode, label_rgb, value_rgb, &mut rows,
            );
        }

        for (k, _) in &rows {
            let kw = visible_width(k);
            if kw > global_max_key {
                global_max_key = kw;
            }
        }

        if !rows.is_empty() {
            prepared_sections.push((section.title.clone(), section.border.clone(), rows));
        }
    }

    let key_col = config.layout.key_width.fixed().unwrap_or(global_max_key);
    let sep = style_fg(&config.layout.separator, muted_rgb, mode);

    for (title, border_override, rows) in prepared_sections {
        let mut rendered_rows = Vec::with_capacity(rows.len());
        for (k, v) in rows {
            if k.is_empty() {
                rendered_rows.push(v);
            } else {
                let pad = key_col.saturating_sub(visible_width(&k));
                rendered_rows.push(format!("{}{}{}{}", k, " ".repeat(pad), sep, v));
            }
        }
        blocks.push((title, border_override, rendered_rows));
    }

    let layout_style = config.layout.style.to_ascii_lowercase();
    if layout_style == "cards" {
        render_cards_layout(header_lines, blocks, &config.layout, &config.colors, mode)
    } else {
        render_flat_layout(header_lines, blocks, &config.layout, &config.colors, mode)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_module_rows(
    data: &ModuleData,
    spec: &ModuleSpec,
    config: &Config,
    icon_pack: IconPack,
    mode: ColorMode,
    default_label_rgb: Rgb,
    value_rgb: Rgb,
    out: &mut Vec<(String, String)>,
) {
    let base_label = spec.label.as_deref().unwrap_or(&data.default_label);
    let icon = spec
        .icon
        .as_deref()
        .unwrap_or_else(|| icon_for(&data.id, icon_pack));
    let fmt = spec.format.as_deref().unwrap_or(&data.default_format);
    let lbl_rgb = spec
        .color
        .as_deref()
        .map(parse_color)
        .unwrap_or(default_label_rgb);

    if data.multi_lines.is_empty() {
        let key = format_key(icon, base_label, lbl_rgb, mode);
        let raw_val = render_template(
            fmt,
            &data.fields,
            data.percent,
            &config.bar,
            &config.colors,
            mode,
        );
        let val = style_value_preserving_ansi(&raw_val, value_rgb, mode);
        out.push((key, val));
    } else {
        for line in &data.multi_lines {
            let full_label = format!("{base_label}{}", line.label_suffix);
            let key = format_key(icon, &full_label, lbl_rgb, mode);
            let raw_val = render_template(
                fmt,
                &line.fields,
                line.percent,
                &config.bar,
                &config.colors,
                mode,
            );
            let val = style_value_preserving_ansi(&raw_val, value_rgb, mode);
            out.push((key, val));
        }
    }
}

fn format_key(icon: &str, label: &str, rgb: Rgb, mode: ColorMode) -> String {
    let text = if icon.is_empty() {
        label.to_string()
    } else {
        format!("{icon} {label}")
    };
    style_bold_fg(&text, rgb, mode)
}

fn style_value_preserving_ansi(val: &str, rgb: Rgb, mode: ColorMode) -> String {
    if mode == ColorMode::None || val.contains('\x1b') {
        val.to_string()
    } else {
        style_fg(val, rgb, mode)
    }
}

fn render_cards_layout(
    header: Vec<String>,
    blocks: Vec<(Option<String>, Option<String>, Vec<String>)>,
    layout: &LayoutConfig,
    colors: &crate::config::schema::ColorConfig,
    mode: ColorMode,
) -> Vec<String> {
    let mut max_inner = header.iter().map(|l| visible_width(l)).max().unwrap_or(0);
    for (title, _, rows) in &blocks {
        if let Some(t) = title {
            max_inner = max_inner.max(visible_width(t) + 4);
        }
        for r in rows {
            max_inner = max_inner.max(visible_width(r));
        }
    }
    if let Some(cap) = layout.max_width {
        max_inner = max_inner.min(cap.saturating_sub(4).max(20));
    }
    let inner_w = max_inner.max(24);

    let border_rgb = parse_color(&colors.border);
    let accent_rgb = parse_color(&colors.accent);
    let mut lines = Vec::new();
    lines.extend(header);

    for (bi, (title, border_override, rows)) in blocks.into_iter().enumerate() {
        if bi > 0 {
            for _ in 0..layout.gap {
                lines.push(String::new());
            }
        }
        let bstyle = border_override.as_deref().unwrap_or(&layout.border);
        let Some(bc) = border_chars(bstyle) else {
            if let Some(t) = title {
                lines.push(style_bold_fg(&t, accent_rgb, mode));
            }
            lines.extend(rows);
            continue;
        };

        let top = if let Some(t) = title {
            let t_label = format!(" {t} ");
            let t_w = visible_width(&t_label);
            let left_bar = bc.h.repeat(1);
            let right_count = (inner_w + 2).saturating_sub(1 + t_w);
            format!(
                "{}{}{}{}",
                style_fg(&format!("{}{}", bc.tl, left_bar), border_rgb, mode),
                style_bold_fg(&t_label, accent_rgb, mode),
                style_fg(&bc.h.repeat(right_count), border_rgb, mode),
                style_fg(bc.tr, border_rgb, mode)
            )
        } else {
            style_fg(
                &format!("{}{}{}", bc.tl, bc.h.repeat(inner_w + 2), bc.tr),
                border_rgb,
                mode,
            )
        };
        lines.push(top);

        let v_styled = style_fg(bc.v, border_rgb, mode);
        for row in rows {
            let fitted = truncate_ansi(&row, inner_w);
            let rw = visible_width(&fitted);
            let pad = inner_w.saturating_sub(rw);
            lines.push(format!("{v_styled} {fitted}{} {v_styled}", " ".repeat(pad)));
        }

        let bottom = style_fg(
            &format!("{}{}{}", bc.bl, bc.h.repeat(inner_w + 2), bc.br),
            border_rgb,
            mode,
        );
        lines.push(bottom);
    }

    lines
}

fn render_flat_layout(
    header: Vec<String>,
    blocks: Vec<(Option<String>, Option<String>, Vec<String>)>,
    layout: &LayoutConfig,
    colors: &crate::config::schema::ColorConfig,
    mode: ColorMode,
) -> Vec<String> {
    let accent_rgb = parse_color(&colors.accent);
    let is_minimal = layout.style.eq_ignore_ascii_case("minimal");
    let mut lines = Vec::new();
    lines.extend(header);

    for (bi, (title, _, rows)) in blocks.into_iter().enumerate() {
        if bi > 0 && !is_minimal {
            lines.push(String::new());
        }
        if !is_minimal {
            if let Some(t) = title {
                lines.push(style_bold_fg(&t, accent_rgb, mode));
            }
        }
        if let Some(cap) = layout.max_width {
            for r in rows {
                lines.push(truncate_ansi(&r, cap));
            }
        } else {
            lines.extend(rows);
        }
    }
    lines
}

pub fn render_color_palette(style: &str, mode: ColorMode) -> String {
    if style.eq_ignore_ascii_case("none") || style.eq_ignore_ascii_case("off") {
        return String::new();
    }
    let swatches = [
        Rgb::new(40, 44, 52),
        Rgb::new(243, 139, 168),
        Rgb::new(166, 227, 161),
        Rgb::new(249, 226, 175),
        Rgb::new(137, 180, 250),
        Rgb::new(203, 166, 247),
        Rgb::new(148, 226, 213),
        Rgb::new(205, 214, 244),
    ];

    let glyph = match style.to_ascii_lowercase().as_str() {
        "blocks" => "███",
        "diamonds" => "◆ ",
        "bars" => "━━ ",
        "pills" => "▄▄ ",
        _ => "● ",
    };

    let mut out = String::new();
    for rgb in swatches {
        out.push_str(&style_fg(glyph, rgb, mode));
    }
    out
}

fn combine_layout(logo: &RenderedLogo, info: &[String], config: &Config) -> RenderedOutput {
    let pos = config.logo.position.to_ascii_lowercase();
    if logo.is_empty() || pos == "none" {
        let lines = info.to_vec();
        let text = lines.join("\n");
        return RenderedOutput { lines, text };
    }

    if let Some((payload, cols, rows)) = &logo.sixel {
        if pos == "top" {
            let mut text = String::new();
            text.push_str(payload);
            text.push('\n');
            text.push_str(&info.join("\n"));
            return RenderedOutput {
                lines: info.to_vec(),
                text,
            };
        }
        let col_offset = cols + config.logo.padding_right;
        let mut text = String::new();
        text.push_str(payload);
        if *rows > 0 {
            text.push_str(&format!("\x1b[{}A", rows));
        }
        for line in info {
            text.push_str(&format!("\r\x1b[{}C{}\n", col_offset, line));
        }
        if info.len() < *rows {
            let extra = rows - info.len();
            for _ in 0..extra {
                text.push('\n');
            }
        }
        return RenderedOutput {
            lines: info.to_vec(),
            text,
        };
    }

    let gap = " ".repeat(config.logo.padding_right);

    if pos == "top" {
        let mut lines = Vec::with_capacity(logo.lines.len() + 1 + info.len());
        lines.extend(logo.lines.iter().cloned());
        lines.push(String::new());
        lines.extend(info.iter().cloned());
        let text = lines.join("\n");
        return RenderedOutput { lines, text };
    }

    let total_rows = logo.lines.len().max(info.len());
    let center = config.logo.align.eq_ignore_ascii_case("center");
    let logo_offset = if center && total_rows > logo.lines.len() {
        (total_rows - logo.lines.len()) / 2
    } else {
        0
    };
    let info_offset = if center && total_rows > info.len() {
        (total_rows - info.len()) / 2
    } else {
        0
    };

    let info_max_w = info.iter().map(|l| visible_width(l)).max().unwrap_or(0);
    let mut lines = Vec::with_capacity(total_rows);

    for row in 0..total_rows {
        let logo_line = if row >= logo_offset && row - logo_offset < logo.lines.len() {
            logo.lines[row - logo_offset].as_str()
        } else {
            ""
        };
        let info_line = if row >= info_offset && row - info_offset < info.len() {
            info[row - info_offset].as_str()
        } else {
            ""
        };

        if pos == "right" {
            let pad = info_max_w.saturating_sub(visible_width(info_line));
            if logo_line.is_empty() {
                lines.push(info_line.to_string());
            } else {
                lines.push(format!(
                    "{}{}{}{}",
                    info_line,
                    " ".repeat(pad),
                    gap,
                    logo_line
                ));
            }
        } else {
            let pad = logo.width.saturating_sub(visible_width(logo_line));
            if info_line.is_empty() {
                lines.push(logo_line.to_string());
            } else {
                lines.push(format!(
                    "{}{}{}{}",
                    logo_line,
                    " ".repeat(pad),
                    gap,
                    info_line
                ));
            }
        }
    }

    let text = lines.join("\n");
    RenderedOutput { lines, text }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collector::{CacheStatus, CollectedModule};

    #[test]
    fn card_borders_align_every_row_identically() {
        let cfg = Config::default();
        let mut modules = BTreeMap::new();
        let mut fields = BTreeMap::new();
        fields.insert("name".into(), "Windows 11 Pro".into());
        fields.insert("display_version".into(), "24H2".into());
        fields.insert("build".into(), "26100".into());
        fields.insert("ubr".into(), "1".into());
        fields.insert("arch".into(), "x86_64".into());
        let os = ModuleData::new("os", "OS", "{name} {display_version}", fields);
        modules.insert(
            "os".into(),
            CollectedModule {
                id: "os".into(),
                data: Some(os),
                duration_ms: 1.0,
                cache_status: CacheStatus::Miss,
                status: CollectStatus::Ok,
            },
        );
        let collected = CollectionResult {
            username: "alice".into(),
            hostname: "workstation".into(),
            modules,
            total_ms: 1.0,
        };

        let mut no_logo = cfg.clone();
        no_logo.logo.position = "none".into();
        let rendered = render_fetch(&no_logo, &collected, None, false);
        let card_lines: Vec<usize> = rendered
            .lines
            .iter()
            .filter(|l| {
                let s = color::strip_ansi(l);
                s.starts_with('╭') || s.starts_with('│') || s.starts_with('╰')
            })
            .map(|l| visible_width(l))
            .collect();
        assert!(!card_lines.is_empty());
        let first_w = card_lines[0];
        assert!(card_lines.iter().all(|&w| w == first_w));
    }

    #[test]
    fn wide_braille_logo_never_exceeds_terminal_width() {
        let cfg = Config::default();
        let mut modules = BTreeMap::new();
        let mut fields = BTreeMap::new();
        fields.insert(
            "name".into(),
            "Windows 11 Enterprise 23H2 (Build 22631.7219) x86_64".into(),
        );
        let os = ModuleData::new("os", "OS", "{name}", fields);
        modules.insert(
            "os".into(),
            CollectedModule {
                id: "os".into(),
                data: Some(os),
                duration_ms: 1.0,
                cache_status: CacheStatus::Miss,
                status: CollectStatus::Ok,
            },
        );
        let collected = CollectionResult {
            username: "Administrator".into(),
            hostname: "KERNELOS-PC".into(),
            modules,
            total_ms: 1.0,
        };
        let wide_braille = format!("{}\n{}", "⣿".repeat(68), "⣿".repeat(68));
        let rendered =
            render_fetch_with_width(&cfg, &collected, Some(&wide_braille), false, Some(100));
        assert!(rendered.lines.iter().all(|l| visible_width(l) <= 100));
    }
}
