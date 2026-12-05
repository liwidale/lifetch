use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};

use crate::render::color::{bg_ansi, fg_ansi, ColorMode, Rgb};

pub fn render_image_halfblock(
    img: &DynamicImage,
    target_cols: u32,
    target_rows: Option<u32>,
    mode: ColorMode,
) -> Vec<String> {
    let (src_w, src_h) = img.dimensions();
    if src_w == 0 || src_h == 0 {
        return Vec::new();
    }

    let cols = target_cols.clamp(8, 120);
    let rows = target_rows.unwrap_or_else(|| {
        let ratio = src_h as f64 / src_w as f64;
        // Each half-block cell holds 2 vertical pixels and terminal cells are ~2:1 tall.
        ((cols as f64 * ratio) / 2.0).round().max(4.0) as u32
    });
    let pixel_h = (rows * 2).max(2);
    let resized = img
        .resize_exact(cols, pixel_h, FilterType::Triangle)
        .to_rgba8();

    let mut lines = Vec::with_capacity(rows as usize);
    for row in 0..rows {
        let y_top = row * 2;
        let y_bot = y_top + 1;
        let mut line = String::with_capacity(cols as usize * 18);

        for x in 0..cols {
            let top = resized.get_pixel(x, y_top);
            let bot = resized.get_pixel(x, y_bot);
            let top_vis = top[3] >= 64;
            let bot_vis = bot[3] >= 64;

            if mode == ColorMode::None {
                let lum = ((top[0] as u16 + top[1] as u16 + top[2] as u16) / 3) as u8;
                let ch = match lum {
                    0..=63 => ' ',
                    64..=127 => '░',
                    128..=191 => '▒',
                    _ => '█',
                };
                line.push(ch);
                continue;
            }

            match (top_vis, bot_vis) {
                (false, false) => line.push_str("\x1b[0m "),
                (true, false) => {
                    let fg = Rgb::new(top[0], top[1], top[2]);
                    line.push_str("\x1b[0m");
                    line.push_str(&fg_ansi(fg, mode));
                    line.push('▀');
                }
                (false, true) => {
                    let fg = Rgb::new(bot[0], bot[1], bot[2]);
                    line.push_str("\x1b[0m");
                    line.push_str(&fg_ansi(fg, mode));
                    line.push('▄');
                }
                (true, true) => {
                    let fg = Rgb::new(top[0], top[1], top[2]);
                    let bg = Rgb::new(bot[0], bot[1], bot[2]);
                    line.push_str(&fg_ansi(fg, mode));
                    line.push_str(&bg_ansi(bg, mode));
                    line.push('▀');
                }
            }
        }
        if mode != ColorMode::None {
            line.push_str("\x1b[0m");
        }
        lines.push(line);
    }

    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::color::visible_width;
    use image::RgbaImage;

    #[test]
    fn encodes_synthetic_image_to_expected_dimensions() {
        let mut raw = RgbaImage::new(16, 16);
        for p in raw.pixels_mut() {
            *p = image::Rgba([56, 189, 248, 255]);
        }
        let dyn_img = DynamicImage::ImageRgba8(raw);
        let lines = render_image_halfblock(&dyn_img, 12, Some(6), ColorMode::TrueColor);
        assert_eq!(lines.len(), 6);
        assert_eq!(visible_width(&lines[0]), 12);
    }
}
