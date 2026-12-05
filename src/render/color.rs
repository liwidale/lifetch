use std::env;
use std::sync::OnceLock;

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    TrueColor,
    Ansi256,
    Ansi16,
    None,
}

impl ColorMode {
    pub fn resolve(spec: &str) -> Self {
        if env::var_os("NO_COLOR").is_some() {
            return Self::None;
        }
        match spec.to_ascii_lowercase().as_str() {
            "none" | "off" => Self::None,
            "16" | "ansi16" => Self::Ansi16,
            "256" | "ansi256" => Self::Ansi256,
            "truecolor" | "24bit" => Self::TrueColor,
            _ => detect_terminal_color_mode(),
        }
    }
}

pub fn detect_terminal_color_mode() -> ColorMode {
    if env::var_os("NO_COLOR").is_some() {
        return ColorMode::None;
    }
    if let Ok(ct) = env::var("COLORTERM") {
        let lower = ct.to_ascii_lowercase();
        if lower.contains("truecolor") || lower.contains("24bit") {
            return ColorMode::TrueColor;
        }
    }
    if env::var_os("WT_SESSION").is_some()
        || env::var_os("WEZTERM_EXECUTABLE").is_some()
        || env::var_os("ALACRITTY_SOCKET").is_some()
        || env::var_os("VSCODE_PID").is_some()
    {
        return ColorMode::TrueColor;
    }
    // Windows 10 1703+ console host supports 24-bit VT colors once enabled.
    ColorMode::TrueColor
}

pub fn windows_accent_raw() -> Rgb {
    static RAW: OnceLock<Rgb> = OnceLock::new();
    *RAW.get_or_init(|| read_dwm_accent().unwrap_or(Rgb::new(0x38, 0xBD, 0xF8)))
}

pub fn windows_accent_color() -> Rgb {
    static ACCENT: OnceLock<Rgb> = OnceLock::new();
    *ACCENT.get_or_init(|| ensure_dark_bg_contrast(windows_accent_raw()))
}

fn ensure_dark_bg_contrast(rgb: Rgb) -> Rgb {
    let lum = 0.2126 * rgb.r as f32 + 0.7152 * rgb.g as f32 + 0.0722 * rgb.b as f32;
    let min_lum = 150.0;
    if lum >= min_lum {
        return rgb;
    }
    let boost = if lum > 1.0 {
        (min_lum - lum) / (255.0 - lum)
    } else {
        0.6
    };
    Rgb::new(
        (rgb.r as f32 + (255.0 - rgb.r as f32) * boost)
            .round()
            .min(255.0) as u8,
        (rgb.g as f32 + (255.0 - rgb.g as f32) * boost)
            .round()
            .min(255.0) as u8,
        (rgb.b as f32 + (255.0 - rgb.b as f32) * boost)
            .round()
            .min(255.0) as u8,
    )
}

fn read_dwm_accent() -> Option<Rgb> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let dwm = hkcu.open_subkey("Software\\Microsoft\\Windows\\DWM").ok()?;
    let val: u32 = dwm
        .get_value("AccentColor")
        .or_else(|_| dwm.get_value("ColorizationColor"))
        .ok()?;
    // AccentColor is stored as ABGR (0xAABBGGRR).
    let r = (val & 0xFF) as u8;
    let g = ((val >> 8) & 0xFF) as u8;
    let b = ((val >> 16) & 0xFF) as u8;
    if r == 0 && g == 0 && b == 0 {
        None
    } else {
        Some(Rgb::new(r, g, b))
    }
}

pub fn parse_color(spec: &str) -> Rgb {
    let s = spec.trim();
    if s.eq_ignore_ascii_case("windows") || s.eq_ignore_ascii_case("system") {
        return windows_accent_color();
    }
    if let Some(hex) = s.strip_prefix('#') {
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            ) {
                return Rgb::new(r, g, b);
            }
        } else if hex.len() == 3 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..1], 16),
                u8::from_str_radix(&hex[1..2], 16),
                u8::from_str_radix(&hex[2..3], 16),
            ) {
                return Rgb::new(r * 17, g * 17, b * 17);
            }
        }
    }
    match s.to_ascii_lowercase().as_str() {
        "black" => Rgb::new(30, 30, 30),
        "red" => Rgb::new(239, 68, 68),
        "green" => Rgb::new(34, 197, 94),
        "yellow" => Rgb::new(234, 179, 8),
        "blue" => Rgb::new(59, 130, 246),
        "magenta" | "purple" => Rgb::new(168, 85, 247),
        "cyan" => Rgb::new(6, 182, 212),
        "white" => Rgb::new(243, 244, 246),
        "gray" | "grey" => Rgb::new(156, 163, 175),
        "orange" => Rgb::new(249, 115, 22),
        "pink" => Rgb::new(236, 72, 153),
        "teal" => Rgb::new(20, 184, 166),
        _ => Rgb::new(229, 231, 235),
    }
}

pub fn fg_ansi(rgb: Rgb, mode: ColorMode) -> String {
    match mode {
        ColorMode::None => String::new(),
        ColorMode::TrueColor => format!("\x1b[38;2;{};{};{}m", rgb.r, rgb.g, rgb.b),
        ColorMode::Ansi256 => format!("\x1b[38;5;{}m", rgb_to_ansi256(rgb)),
        ColorMode::Ansi16 => format!("\x1b[{}m", rgb_to_ansi16_fg(rgb)),
    }
}

pub fn bg_ansi(rgb: Rgb, mode: ColorMode) -> String {
    match mode {
        ColorMode::None => String::new(),
        ColorMode::TrueColor => format!("\x1b[48;2;{};{};{}m", rgb.r, rgb.g, rgb.b),
        ColorMode::Ansi256 => format!("\x1b[48;5;{}m", rgb_to_ansi256(rgb)),
        ColorMode::Ansi16 => format!("\x1b[{}m", rgb_to_ansi16_fg(rgb) + 10),
    }
}

pub fn style_fg(text: &str, rgb: Rgb, mode: ColorMode) -> String {
    if mode == ColorMode::None {
        return text.to_string();
    }
    format!("{}{}\x1b[0m", fg_ansi(rgb, mode), text)
}

pub fn style_bold_fg(text: &str, rgb: Rgb, mode: ColorMode) -> String {
    if mode == ColorMode::None {
        return text.to_string();
    }
    format!("\x1b[1m{}{}\x1b[0m", fg_ansi(rgb, mode), text)
}

pub fn interpolate_gradient(stops: &[Rgb], t: f32) -> Rgb {
    if stops.is_empty() {
        return Rgb::new(56, 189, 248);
    }
    if stops.len() == 1 {
        return stops[0];
    }
    let clamped = t.clamp(0.0, 1.0);
    let scaled = clamped * (stops.len() - 1) as f32;
    let idx = (scaled.floor() as usize).min(stops.len() - 2);
    let frac = scaled - idx as f32;
    let a = stops[idx];
    let b = stops[idx + 1];
    Rgb::new(
        lerp_u8(a.r, b.r, frac),
        lerp_u8(a.g, b.g, frac),
        lerp_u8(a.b, b.b, frac),
    )
}

pub fn colorize_gradient_line(line: &str, stops: &[Rgb], mode: ColorMode) -> String {
    if mode == ColorMode::None || stops.is_empty() {
        return line.to_string();
    }
    let chars: Vec<char> = line.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let denom = (chars.len().saturating_sub(1)).max(1) as f32;
    let mut out = String::with_capacity(line.len() * 4);
    for (i, ch) in chars.iter().enumerate() {
        if *ch == ' ' {
            out.push(' ');
            continue;
        }
        let rgb = interpolate_gradient(stops, i as f32 / denom);
        out.push_str(&fg_ansi(rgb, mode));
        out.push(*ch);
    }
    out.push_str("\x1b[0m");
    out
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn rgb_to_ansi256(rgb: Rgb) -> u8 {
    if rgb.r == rgb.g && rgb.g == rgb.b {
        if rgb.r < 8 {
            return 16;
        }
        if rgb.r > 248 {
            return 231;
        }
        return (((rgb.r as f32 - 8.0) / 247.0) * 24.0).round() as u8 + 232;
    }
    let r = (rgb.r as f32 / 255.0 * 5.0).round() as u8;
    let g = (rgb.g as f32 / 255.0 * 5.0).round() as u8;
    let b = (rgb.b as f32 / 255.0 * 5.0).round() as u8;
    16 + 36 * r + 6 * g + b
}

fn rgb_to_ansi16_fg(rgb: Rgb) -> u8 {
    let bright = rgb.r > 170 || rgb.g > 170 || rgb.b > 170;
    let r = rgb.r > 120;
    let g = rgb.g > 120;
    let b = rgb.b > 120;
    let base = match (r, g, b) {
        (false, false, false) => 30,
        (true, false, false) => 31,
        (false, true, false) => 32,
        (true, true, false) => 33,
        (false, false, true) => 34,
        (true, false, true) => 35,
        (false, true, true) => 36,
        (true, true, true) => 37,
    };
    if bright {
        base + 60
    } else {
        base
    }
}

pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(&next) = chars.peek() {
                if next == '[' {
                    chars.next();
                    for sc in chars.by_ref() {
                        if ('@'..='~').contains(&sc) {
                            break;
                        }
                    }
                    continue;
                } else if next == 'P' || next == ']' {
                    chars.next();
                    while let Some(sc) = chars.next() {
                        if sc == '\x07' {
                            break;
                        }
                        if sc == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

pub fn visible_width(input: &str) -> usize {
    UnicodeWidthStr::width(strip_ansi(input).as_str())
}

pub fn truncate_ansi(input: &str, max_width: usize) -> String {
    if visible_width(input) <= max_width {
        return input.to_string();
    }
    if max_width == 0 {
        return String::new();
    }
    let target = max_width.saturating_sub(1);
    let mut out = String::with_capacity(input.len());
    let mut width = 0usize;
    let mut has_ansi = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '\x1b' {
            has_ansi = true;
            out.push(c);
            if let Some(&next) = chars.peek() {
                if next == '[' {
                    out.push(chars.next().unwrap());
                    for sc in chars.by_ref() {
                        out.push(sc);
                        if ('@'..='~').contains(&sc) {
                            break;
                        }
                    }
                    continue;
                }
            }
            continue;
        }
        let cw = UnicodeWidthChar::width(c).unwrap_or(0);
        if width + cw > target {
            break;
        }
        out.push(c);
        width += cw;
    }

    if max_width >= 1 {
        out.push('…');
    }
    if has_ansi {
        out.push_str("\x1b[0m");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_named_colors() {
        assert_eq!(parse_color("#38BDF8"), Rgb::new(0x38, 0xBD, 0xF8));
        assert_eq!(parse_color("#0F8"), Rgb::new(0x00, 0xFF, 0x88));
        assert_eq!(parse_color("cyan"), Rgb::new(6, 182, 212));
    }

    #[test]
    fn strip_ansi_and_visible_width_ignore_escapes() {
        let styled = "\x1b[1m\x1b[38;2;56;189;248mWindows 11\x1b[0m";
        assert_eq!(strip_ansi(styled), "Windows 11");
        assert_eq!(visible_width(styled), 10);
    }

    #[test]
    fn gradient_interpolation_midpoint() {
        let stops = [Rgb::new(0, 0, 0), Rgb::new(100, 200, 50)];
        assert_eq!(interpolate_gradient(&stops, 0.5), Rgb::new(50, 100, 25));
    }

    #[test]
    fn truncate_ansi_preserves_width_limit_and_resets_color() {
        let styled = "\x1b[38;2;56;189;248mAMD Ryzen 7 5700X3D 8-Core Processor\x1b[0m";
        let cut = truncate_ansi(styled, 15);
        assert!(visible_width(&cut) <= 15);
        assert!(cut.ends_with("\x1b[0m"));
        assert!(strip_ansi(&cut).ends_with('…'));
    }
}
