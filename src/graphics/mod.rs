pub mod builtins;
pub mod halfblock;
pub mod sixel;

use std::fs;
use std::path::Path;

use crate::collector::core::supports_sixel;
use crate::config::schema::{ColorConfig, LogoConfig};
use crate::render::color::{
    colorize_gradient_line, interpolate_gradient, parse_color, style_fg, visible_width, ColorMode,
    Rgb,
};

#[derive(Debug, Clone)]
pub struct RenderedLogo {
    pub lines: Vec<String>,
    pub width: usize,
    pub sixel: Option<(String, usize, usize)>,
}

impl RenderedLogo {
    pub fn empty() -> Self {
        Self {
            lines: Vec::new(),
            width: 0,
            sixel: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.sixel.is_none()
    }
}

pub fn load_logo(
    logo_cfg: &LogoConfig,
    colors: &ColorConfig,
    mode: ColorMode,
    embedded_art: Option<&str>,
) -> RenderedLogo {
    if logo_cfg.position.eq_ignore_ascii_case("none")
        || logo_cfg.source.eq_ignore_ascii_case("none")
        || logo_cfg.source.trim().is_empty()
    {
        return RenderedLogo::empty();
    }

    if let Some(art) = embedded_art {
        return render_text_logo(art, logo_cfg, colors, mode);
    }

    let src = logo_cfg.source.trim();
    if let Some(name) = src.strip_prefix("builtin:") {
        let art = builtins::get_builtin_logo(name)
            .or_else(|| builtins::get_builtin_logo("win11"))
            .unwrap_or("");
        return render_text_logo(art, logo_cfg, colors, mode);
    }

    if let Some(path) = src.strip_prefix("image:") {
        return render_image_file(Path::new(path), logo_cfg, mode);
    }

    if let Some(path) = src.strip_prefix("file:") {
        if let Ok(art) = fs::read_to_string(path) {
            return render_text_logo(&art, logo_cfg, colors, mode);
        }
        return RenderedLogo::empty();
    }

    if let Some(art) = builtins::get_builtin_logo(src) {
        return render_text_logo(art, logo_cfg, colors, mode);
    }

    let p = Path::new(src);
    if p.is_file() {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
            return render_image_file(p, logo_cfg, mode);
        }
        if let Ok(art) = fs::read_to_string(p) {
            return render_text_logo(&art, logo_cfg, colors, mode);
        }
    }

    let fallback = builtins::get_builtin_logo("win11").unwrap_or("");
    render_text_logo(fallback, logo_cfg, colors, mode)
}

fn render_image_file(path: &Path, logo_cfg: &LogoConfig, mode: ColorMode) -> RenderedLogo {
    let Ok(img) = image::open(path) else {
        return RenderedLogo::empty();
    };
    let target_w = logo_cfg.width.unwrap_or(32);
    let use_sixel = match logo_cfg.renderer.to_ascii_lowercase().as_str() {
        "sixel" => true,
        "halfblock" | "ascii" => false,
        _ => supports_sixel(),
    };

    if use_sixel && mode != ColorMode::None {
        let (payload, cols, rows) = sixel::render_image_sixel(&img, target_w, logo_cfg.height);
        return RenderedLogo {
            lines: Vec::new(),
            width: cols,
            sixel: Some((payload, cols, rows)),
        };
    }

    let lines = halfblock::render_image_halfblock(&img, target_w, logo_cfg.height, mode);
    let width = lines.iter().map(|l| visible_width(l)).max().unwrap_or(0);
    RenderedLogo {
        lines,
        width,
        sixel: None,
    }
}

fn render_text_logo(
    art: &str,
    logo_cfg: &LogoConfig,
    colors: &ColorConfig,
    mode: ColorMode,
) -> RenderedLogo {
    let cleaned = art.strip_prefix('\u{feff}').unwrap_or(art);
    let raw_lines: Vec<&str> = cleaned.lines().collect();
    if raw_lines.is_empty() {
        return RenderedLogo::empty();
    }

    let has_ansi = art.contains('\x1b');
    let color_mode = logo_cfg.color_mode.to_ascii_lowercase();

    let stops: Vec<Rgb> = if !logo_cfg.gradient.is_empty() {
        logo_cfg.gradient.iter().map(|s| parse_color(s)).collect()
    } else if !colors.gradient.is_empty() {
        colors.gradient.iter().map(|s| parse_color(s)).collect()
    } else {
        vec![parse_color(&colors.primary), parse_color(&colors.secondary)]
    };

    let solid_rgb = if !logo_cfg.color.trim().is_empty()
        && !logo_cfg.color.eq_ignore_ascii_case("accent")
        && !logo_cfg.color.eq_ignore_ascii_case("primary")
    {
        parse_color(&logo_cfg.color)
    } else {
        parse_color(&colors.primary)
    };
    let total_lines = raw_lines.len().max(1);
    let mut styled_lines = Vec::with_capacity(raw_lines.len());

    for (idx, line) in raw_lines.iter().enumerate() {
        let rendered = if (has_ansi && color_mode == "original") || mode == ColorMode::None {
            (*line).to_string()
        } else if color_mode == "theme" || color_mode == "solid" {
            style_fg(line, solid_rgb, mode)
        } else {
            let t = idx as f32 / (total_lines.saturating_sub(1).max(1)) as f32;
            let row_start = interpolate_gradient(&stops, (t * 0.6).clamp(0.0, 1.0));
            let row_end = interpolate_gradient(&stops, (0.4 + t * 0.6).clamp(0.0, 1.0));
            colorize_gradient_line(line, &[row_start, row_end], mode)
        };
        styled_lines.push(rendered);
    }

    let width = styled_lines
        .iter()
        .map(|l| visible_width(l))
        .max()
        .unwrap_or(0);
    RenderedLogo {
        lines: styled_lines,
        width,
        sixel: None,
    }
}
