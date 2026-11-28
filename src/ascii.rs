//! Render flag PNGs as truecolor ANSI art.

use std::fmt::Write;

use anyhow::{Context, Result};
use image::{DynamicImage, imageops::FilterType};

/// Output dimensions in terminal characters.
pub struct FlagSize {
    pub width: u16,
    pub height: u16,
}

/// Darkest → brightest glyph ramp.
const RAMP: &[u8] = b" .:-=+*#%@";

/// Convert a PNG flag into colored ASCII art: every pixel becomes a
/// brightness-mapped glyph painted with the pixel's truecolor ANSI
/// escape. A single trailing `[0m` resets each line.
///
/// The escapes are emitted unconditionally — the art is meant for
/// terminals and is stored in the cache as-is.
pub fn png_to_ascii(png: &[u8], size: &FlagSize) -> Result<String> {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .context("could not decode flag PNG")?;
    Ok(image_to_ascii(&img, size))
}

fn image_to_ascii(img: &DynamicImage, size: &FlagSize) -> String {
    let img = img
        .resize_exact(size.width as u32, size.height as u32, FilterType::Triangle)
        .to_rgba8();

    // Per cell: 24 (fg) + 24 (bg) escape bytes + 2 chars + a newline's
    // worth of slack.
    let mut out = String::with_capacity(img.width() as usize * img.height() as usize * 50);
    let mut prev: Option<[u8; 3]> = None;
    for y in 0..img.height() {
        for x in 0..img.width() {
            let p = img.get_pixel(x, y);
            let [r, g, b] = [p[0], p[1], p[2]];
            let rgb = [r, g, b];
            if prev != Some(rgb) {
                let _ = write!(out, "\x1b[38;2;{r};{g};{b}m");
                prev = Some(rgb);
            }
            // Rec. 601 luma over black, in integer math: three
            // multiply-adds instead of per-pixel float ops.
            let luma = 299 * r as u32 + 587 * g as u32 + 114 * b as u32;
            let scaled = luma * p[3] as u32;
            const DEN: u32 = 255_000 * 255;
            let idx = ((scaled * (RAMP.len() as u32 - 1) + DEN / 2) / DEN) as usize;
            out.push(RAMP[idx.min(RAMP.len() - 1)] as char);
        }
        out.push_str("\x1b[0m\n");
        prev = None;
    }
    out
}
