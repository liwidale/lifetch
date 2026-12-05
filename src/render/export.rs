use std::fmt::Write;

use crate::render::color::{visible_width, Rgb};

#[derive(Debug, Clone)]
pub struct StyledSpan {
    pub text: String,
    pub fg: Option<Rgb>,
    pub bg: Option<Rgb>,
    pub bold: bool,
    pub dim: bool,
}

pub fn parse_ansi_spans(line: &str) -> Vec<StyledSpan> {
    let mut spans = Vec::new();
    let mut fg: Option<Rgb> = None;
    let mut bg: Option<Rgb> = None;
    let mut bold = false;
    let mut dim = false;
    let mut buf = String::new();

    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;

    while i < chars.len() {
        if chars[i] == '\x1b' && i + 1 < chars.len() && chars[i + 1] == '[' {
            if !buf.is_empty() {
                spans.push(StyledSpan {
                    text: std::mem::take(&mut buf),
                    fg,
                    bg,
                    bold,
                    dim,
                });
            }
            i += 2;
            let start = i;
            while i < chars.len() && !('@'..='~').contains(&chars[i]) {
                i += 1;
            }
            if i < chars.len() && chars[i] == 'm' {
                let code_str: String = chars[start..i].iter().collect();
                apply_sgr(&code_str, &mut fg, &mut bg, &mut bold, &mut dim);
            }
            i += 1;
            continue;
        }
        buf.push(chars[i]);
        i += 1;
    }

    if !buf.is_empty() {
        spans.push(StyledSpan {
            text: buf,
            fg,
            bg,
            bold,
            dim,
        });
    }

    spans
}

fn apply_sgr(
    code_str: &str,
    fg: &mut Option<Rgb>,
    bg: &mut Option<Rgb>,
    bold: &mut bool,
    dim: &mut bool,
) {
    if code_str.is_empty() {
        *fg = None;
        *bg = None;
        *bold = false;
        *dim = false;
        return;
    }
    let nums: Vec<u16> = code_str
        .split(';')
        .filter_map(|p| p.parse::<u16>().ok())
        .collect();
    let mut idx = 0usize;
    while idx < nums.len() {
        match nums[idx] {
            0 => {
                *fg = None;
                *bg = None;
                *bold = false;
                *dim = false;
            }
            1 => *bold = true,
            2 => *dim = true,
            22 => {
                *bold = false;
                *dim = false;
            }
            39 => *fg = None,
            49 => *bg = None,
            38 if idx + 4 < nums.len() && nums[idx + 1] == 2 => {
                *fg = Some(Rgb::new(
                    nums[idx + 2] as u8,
                    nums[idx + 3] as u8,
                    nums[idx + 4] as u8,
                ));
                idx += 4;
            }
            48 if idx + 4 < nums.len() && nums[idx + 1] == 2 => {
                *bg = Some(Rgb::new(
                    nums[idx + 2] as u8,
                    nums[idx + 3] as u8,
                    nums[idx + 4] as u8,
                ));
                idx += 4;
            }
            38 if idx + 2 < nums.len() && nums[idx + 1] == 5 => {
                *fg = Some(ansi256_to_rgb(nums[idx + 2] as u8));
                idx += 2;
            }
            48 if idx + 2 < nums.len() && nums[idx + 1] == 5 => {
                *bg = Some(ansi256_to_rgb(nums[idx + 2] as u8));
                idx += 2;
            }
            n @ 30..=37 => *fg = Some(ansi16_to_rgb((n - 30) as u8, false)),
            n @ 90..=97 => *fg = Some(ansi16_to_rgb((n - 90) as u8, true)),
            n @ 40..=47 => *bg = Some(ansi16_to_rgb((n - 40) as u8, false)),
            n @ 100..=107 => *bg = Some(ansi16_to_rgb((n - 100) as u8, true)),
            _ => {}
        }
        idx += 1;
    }
}

fn ansi16_to_rgb(idx: u8, bright: bool) -> Rgb {
    match (idx, bright) {
        (0, false) => Rgb::new(40, 44, 52),
        (1, false) => Rgb::new(224, 108, 117),
        (2, false) => Rgb::new(152, 195, 121),
        (3, false) => Rgb::new(229, 192, 123),
        (4, false) => Rgb::new(97, 175, 239),
        (5, false) => Rgb::new(198, 120, 221),
        (6, false) => Rgb::new(86, 182, 194),
        (7, false) => Rgb::new(171, 178, 191),
        (0, true) => Rgb::new(92, 99, 112),
        (1, true) => Rgb::new(243, 139, 168),
        (2, true) => Rgb::new(166, 227, 161),
        (3, true) => Rgb::new(249, 226, 175),
        (4, true) => Rgb::new(137, 180, 250),
        (5, true) => Rgb::new(203, 166, 247),
        (6, true) => Rgb::new(148, 226, 213),
        _ => Rgb::new(243, 244, 246),
    }
}

fn ansi256_to_rgb(code: u8) -> Rgb {
    if code < 8 {
        return ansi16_to_rgb(code, false);
    }
    if code < 16 {
        return ansi16_to_rgb(code - 8, true);
    }
    if code >= 232 {
        let g = (code - 232) * 10 + 8;
        return Rgb::new(g, g, g);
    }
    let idx = code - 16;
    let r = (idx / 36) * 51;
    let g = ((idx % 36) / 6) * 51;
    let b = (idx % 6) * 51;
    Rgb::new(r, g, b)
}

pub fn export_svg(lines: &[String], title: &str) -> String {
    let char_w = 8.4f64;
    let line_h = 18.0f64;
    let pad_x = 24.0f64;
    let pad_top = 44.0f64;
    let pad_bot = 22.0f64;

    let max_cols = lines
        .iter()
        .map(|l| visible_width(l))
        .max()
        .unwrap_or(40)
        .max(20);
    let svg_w = (max_cols as f64 * char_w + pad_x * 2.0).ceil() as u32;
    let svg_h = (lines.len().max(1) as f64 * line_h + pad_top + pad_bot).ceil() as u32;

    let mut out = String::with_capacity(lines.len() * 256);
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{svg_w}" height="{svg_h}" viewBox="0 0 {svg_w} {svg_h}">"#
    );
    let _ = writeln!(
        out,
        r##"  <rect width="{svg_w}" height="{svg_h}" rx="12" fill="#0F111A" stroke="#262A38" stroke-width="1"/>"##
    );
    let _ = writeln!(
        out,
        r##"  <circle cx="22" cy="20" r="5" fill="#F38BA8"/><circle cx="38" cy="20" r="5" fill="#F9E2AF"/><circle cx="54" cy="20" r="5" fill="#A6E3A1"/>"##
    );
    let _ = writeln!(
        out,
        r##"  <text x="{}" y="24" text-anchor="middle" fill="#8F96A8" font-family="Cascadia Mono, Consolas, monospace" font-size="12">{}</text>"##,
        svg_w / 2,
        xml_escape(title)
    );

    let mut bg_rects = String::new();
    let mut text_elems = String::new();

    for (row_idx, line) in lines.iter().enumerate() {
        let y_top = pad_top + row_idx as f64 * line_h;
        let y_baseline = y_top + 13.5;
        let spans = parse_ansi_spans(line);

        let mut col = 0usize;
        let _ = write!(
            text_elems,
            r##"  <text x="{pad_x:.1}" y="{y_baseline:.1}" fill="#E5E7EB" font-family="Cascadia Mono, Consolas, Menlo, monospace" font-size="13.5" xml:space="preserve">"##
        );

        for span in spans {
            let span_cols = visible_width(&span.text);
            if let Some(bg) = span.bg {
                let rx = pad_x + col as f64 * char_w;
                let rw = span_cols as f64 * char_w;
                let _ = writeln!(
                    bg_rects,
                    r#"  <rect x="{rx:.1}" y="{y_top:.1}" width="{rw:.1}" height="{line_h:.1}" fill="{}"/>"#,
                    bg.to_hex()
                );
            }
            col += span_cols;

            let mut attrs = String::new();
            if let Some(fg) = span.fg {
                let _ = write!(attrs, r#" fill="{}""#, fg.to_hex());
            }
            if span.bold {
                attrs.push_str(r#" font-weight="700""#);
            }
            if span.dim {
                attrs.push_str(r#" opacity="0.65""#);
            }
            let _ = write!(
                text_elems,
                "<tspan{attrs}>{}</tspan>",
                xml_escape(&span.text)
            );
        }
        text_elems.push_str("</text>\n");
    }

    out.push_str(&bg_rects);
    out.push_str(&text_elems);
    out.push_str("</svg>\n");
    out
}

pub fn export_html(lines: &[String], title: &str) -> String {
    let mut out = String::with_capacity(lines.len() * 256);
    let _ = writeln!(out, "<!DOCTYPE html>");
    let _ = writeln!(out, "<html lang=\"en\">");
    let _ = writeln!(out, "<head>");
    let _ = writeln!(out, "  <meta charset=\"utf-8\">");
    let _ = writeln!(out, "  <title>{}</title>", xml_escape(title));
    let _ = writeln!(
        out,
        "  <style>body{{margin:0;padding:32px;background:#090B10;color:#E5E7EB;display:flex;justify-content:center;}} .card{{background:#0F111A;border:1px solid #262A38;border-radius:12px;padding:20px 26px;box-shadow:0 12px 40px rgba(0,0,0,.45);}} pre{{margin:0;font-family:'Cascadia Mono','Consolas','Courier New',monospace;font-size:14px;line-height:1.35;}}</style>"
    );
    let _ = writeln!(out, "</head>");
    let _ = writeln!(out, "<body>");
    let _ = writeln!(out, "  <div class=\"card\"><pre>");

    for line in lines {
        let spans = parse_ansi_spans(line);
        for span in spans {
            let mut style = String::new();
            if let Some(fg) = span.fg {
                let _ = write!(style, "color:{};", fg.to_hex());
            }
            if let Some(bg) = span.bg {
                let _ = write!(style, "background:{};", bg.to_hex());
            }
            if span.bold {
                style.push_str("font-weight:700;");
            }
            if span.dim {
                style.push_str("opacity:0.65;");
            }
            if style.is_empty() {
                out.push_str(&xml_escape(&span.text));
            } else {
                let _ = write!(
                    out,
                    "<span style=\"{style}\">{}</span>",
                    xml_escape(&span.text)
                );
            }
        }
        out.push('\n');
    }

    let _ = writeln!(out, "  </pre></div>");
    let _ = writeln!(out, "</body>");
    let _ = writeln!(out, "</html>");
    out
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exports_valid_svg_and_html_with_escaping() {
        let lines = vec!["\x1b[1m\x1b[38;2;56;189;248mOS <Windows & 11>\x1b[0m".to_string()];
        let svg = export_svg(&lines, "lifetch");
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("#38BDF8"));
        assert!(svg.contains("OS &lt;Windows &amp; 11&gt;"));
        assert!(svg.trim_end().ends_with("</svg>"));

        let html = export_html(&lines, "lifetch");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("color:#38BDF8;"));
        assert!(html.contains("OS &lt;Windows &amp; 11&gt;"));
    }
}
