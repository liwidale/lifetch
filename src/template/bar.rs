use crate::config::schema::{BarConfig, ColorConfig};
use crate::render::color::{fg_ansi, parse_color, ColorMode};

pub fn render_bar(
    percent: f64,
    cfg: &BarConfig,
    colors: &ColorConfig,
    mode: ColorMode,
    width_override: Option<usize>,
    style_override: Option<&str>,
) -> String {
    let width = width_override.unwrap_or(cfg.width).clamp(4, 40);
    let style = style_override.unwrap_or(&cfg.style).to_ascii_lowercase();
    let pct = percent.clamp(0.0, 100.0);

    let fill_rgb = if cfg.color_by_threshold {
        if pct >= 85.0 {
            parse_color(&colors.crit)
        } else if pct >= 60.0 {
            parse_color(&colors.warn)
        } else {
            parse_color(&colors.ok)
        }
    } else {
        parse_color(&colors.accent)
    };
    let empty_rgb = parse_color(&colors.muted);

    let (default_filled, default_empty) = match style.as_str() {
        "thin" => ("━", "─"),
        "dots" => ("●", "○"),
        "ascii" => ("#", "-"),
        _ => ("█", "░"),
    };

    let filled_ch = cfg.filled_char.as_deref().unwrap_or(default_filled);
    let empty_ch = cfg.empty_char.as_deref().unwrap_or(default_empty);

    let (filled_part, partial_part, empty_count) = if style == "smooth" {
        let exact = (pct / 100.0) * width as f64;
        let full = (exact.floor() as usize).min(width);
        let rem = exact - full as f64;
        let partials = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
        let p_idx = if full < width {
            ((rem * 8.0).round() as usize).min(7)
        } else {
            0
        };
        let p_str = partials[p_idx];
        let used_cells = full + usize::from(!p_str.is_empty());
        (
            filled_ch.repeat(full),
            p_str.to_string(),
            width.saturating_sub(used_cells),
        )
    } else {
        let filled_count = ((pct / 100.0) * width as f64).round() as usize;
        let filled_count = filled_count.min(width);
        (
            filled_ch.repeat(filled_count),
            String::new(),
            width.saturating_sub(filled_count),
        )
    };

    let empty_part = empty_ch.repeat(empty_count);
    let mut out = if mode == ColorMode::None {
        format!("[{filled_part}{partial_part}{empty_part}]")
    } else {
        format!(
            "{}{}{}{}{}\x1b[0m",
            fg_ansi(fill_rgb, mode),
            filled_part,
            partial_part,
            fg_ansi(empty_rgb, mode),
            empty_part
        )
    };

    if cfg.show_percent {
        out.push_str(&format!(" {:.0}%", pct));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::color::strip_ansi;

    #[test]
    fn renders_expected_width_for_blocks_and_ascii() {
        let bar_cfg = BarConfig {
            width: 10,
            style: "ascii".into(),
            ..BarConfig::default()
        };
        let colors = ColorConfig::default();
        let rendered = render_bar(50.0, &bar_cfg, &colors, ColorMode::TrueColor, None, None);
        assert_eq!(strip_ansi(&rendered), "#####-----");
    }

    #[test]
    fn clamps_out_of_range_percentages() {
        let bar_cfg = BarConfig {
            width: 8,
            style: "ascii".into(),
            ..BarConfig::default()
        };
        let colors = ColorConfig::default();
        assert_eq!(
            strip_ansi(&render_bar(
                150.0,
                &bar_cfg,
                &colors,
                ColorMode::TrueColor,
                None,
                None
            )),
            "########"
        );
        assert_eq!(
            strip_ansi(&render_bar(
                -20.0,
                &bar_cfg,
                &colors,
                ColorMode::TrueColor,
                None,
                None
            )),
            "--------"
        );
    }
}
