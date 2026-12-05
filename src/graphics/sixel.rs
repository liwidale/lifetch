use std::collections::HashMap;
use std::fmt::Write;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView};

pub fn render_image_sixel(
    img: &DynamicImage,
    target_cols: u32,
    target_rows: Option<u32>,
) -> (String, usize, usize) {
    let (src_w, src_h) = img.dimensions();
    if src_w == 0 || src_h == 0 {
        return (String::new(), 0, 0);
    }

    // Standard Windows Terminal cell approximation: ~9x18 px per character cell.
    let cell_w = 9u32;
    let cell_h = 18u32;
    let cols = target_cols.clamp(12, 80);
    let px_w = cols * cell_w;
    let px_h = target_rows.map(|r| r * cell_h).unwrap_or_else(|| {
        let ratio = src_h as f64 / src_w as f64;
        (px_w as f64 * ratio).round().max(18.0) as u32
    });
    let rows = (px_h + cell_h - 1) / cell_h;

    let resized = img
        .resize_exact(px_w, px_h, FilterType::Triangle)
        .to_rgba8();

    // Quantize to a compact 6x6x6 RGB cube (max 216 palette slots).
    let mut palette_map: HashMap<(u8, u8, u8), u16> = HashMap::new();
    let mut palette_list: Vec<(u8, u8, u8)> = Vec::new();
    let mut indexed: Vec<Option<u16>> = Vec::with_capacity((px_w * px_h) as usize);

    for y in 0..px_h {
        for x in 0..px_w {
            let p = resized.get_pixel(x, y);
            if p[3] < 64 {
                indexed.push(None);
                continue;
            }
            let key = (quant6(p[0]), quant6(p[1]), quant6(p[2]));
            let id = *palette_map.entry(key).or_insert_with(|| {
                let idx = palette_list.len() as u16;
                palette_list.push(key);
                idx
            });
            indexed.push(Some(id));
        }
    }

    let mut out = String::with_capacity(px_w as usize * rows as usize * 2);
    let _ = write!(out, "\x1bPq\"1;1;{};{}", px_w, px_h);
    for (idx, &(r, g, b)) in palette_list.iter().enumerate() {
        let rp = (r as u32 * 100) / 255;
        let gp = (g as u32 * 100) / 255;
        let bp = (b as u32 * 100) / 255;
        let _ = write!(out, "#{};2;{};{};{}", idx, rp, gp, bp);
    }

    let bands = (px_h + 5) / 6;
    for band in 0..bands {
        let y0 = band * 6;
        let mut band_colors: Vec<u16> = Vec::new();
        for dy in 0..6 {
            let y = y0 + dy;
            if y >= px_h {
                break;
            }
            for x in 0..px_w {
                if let Some(c) = indexed[(y * px_w + x) as usize] {
                    if !band_colors.contains(&c) {
                        band_colors.push(c);
                    }
                }
            }
        }

        for (ci, &color_id) in band_colors.iter().enumerate() {
            if ci > 0 {
                out.push('$');
            }
            let _ = write!(out, "#{}", color_id);
            let mut run_ch: Option<char> = None;
            let mut run_len = 0usize;

            for x in 0..px_w {
                let mut mask = 0u8;
                for dy in 0..6 {
                    let y = y0 + dy;
                    if y < px_h && indexed[(y * px_w + x) as usize] == Some(color_id) {
                        mask |= 1 << dy;
                    }
                }
                let ch = (mask + 63) as char;
                if run_ch == Some(ch) {
                    run_len += 1;
                } else {
                    flush_rle(&mut out, run_ch, run_len);
                    run_ch = Some(ch);
                    run_len = 1;
                }
            }
            flush_rle(&mut out, run_ch, run_len);
        }

        if band + 1 < bands {
            out.push('-');
        }
    }

    out.push_str("\x1b\\");
    (out, cols as usize, rows as usize)
}

fn quant6(v: u8) -> u8 {
    let bucket = ((v as u16 * 5 + 127) / 255) as u8;
    bucket * 51
}

fn flush_rle(out: &mut String, ch: Option<char>, count: usize) {
    let Some(c) = ch else {
        return;
    };
    if count >= 4 {
        let _ = write!(out, "!{}{}", count, c);
    } else {
        for _ in 0..count {
            out.push(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn generates_valid_sixel_envelope() {
        let mut raw = RgbaImage::new(24, 24);
        for p in raw.pixels_mut() {
            *p = image::Rgba([255, 80, 40, 255]);
        }
        let dyn_img = DynamicImage::ImageRgba8(raw);
        let (payload, cols, rows) = render_image_sixel(&dyn_img, 16, Some(4));
        assert!(payload.starts_with("\x1bPq"));
        assert!(payload.ends_with("\x1b\\"));
        assert_eq!(cols, 16);
        assert_eq!(rows, 4);
    }
}
