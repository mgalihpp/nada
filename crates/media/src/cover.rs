//! Cover and avatar images: decode, square-crop, resize to 64/300/640 px JPEG, and pick a
//! dominant colour. Re-encoding drops EXIF and anything else embedded in the upload.

use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};

pub const SIZES: [u32; 3] = nada_core::media::COVER_SIZES;

#[derive(Debug, thiserror::Error)]
pub enum CoverError {
    #[error("gambar tidak bisa dibaca")]
    Decode,
    #[error("gambar terlalu kecil (minimal 64 px)")]
    TooSmall,
}

pub struct ProcessedCover {
    /// `(size_px, jpeg_bytes)` for each of [`SIZES`].
    pub sizes: Vec<(u32, Vec<u8>)>,
    /// Dominant colour, darkened for white text, as `#RRGGBB`.
    pub color: String,
}

/// CPU-bound; call from `tokio::task::spawn_blocking`.
pub fn process(bytes: &[u8]) -> Result<ProcessedCover, CoverError> {
    let img = image::load_from_memory(bytes).map_err(|_| CoverError::Decode)?;
    let (w, h) = img.dimensions();
    if w.min(h) < 64 {
        return Err(CoverError::TooSmall);
    }
    let side = w.min(h);
    let square = img.crop_imm((w - side) / 2, (h - side) / 2, side, side);
    let mut sizes = Vec::with_capacity(SIZES.len());
    for size in SIZES {
        let resized = square.resize_exact(size, size, FilterType::Lanczos3).to_rgb8();
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(resized).write_to(&mut out, ImageFormat::Jpeg).map_err(|_| CoverError::Decode)?;
        sizes.push((size, out.into_inner()));
    }
    Ok(ProcessedCover { sizes, color: dominant_color(&square) })
}

/// Dominant colour of an image already saved by [`process`], for rows that predate storing it.
pub fn color_of(bytes: &[u8]) -> Result<String, CoverError> {
    let img = image::load_from_memory(bytes).map_err(|_| CoverError::Decode)?;
    Ok(dominant_color(&img))
}

/// Relative luminance the tint is scaled to: dark enough for white text (about 8:1), light
/// enough that the hue still shows. The banners mix it further toward the page.
const TINT_LUMINANCE: f64 = 0.09;
/// Greyish images get a darker grey, close to the old neutral tint.
const GREY_LUMINANCE: f64 = 0.05;
const HUE_BINS: usize = 12;

/// The most vivid colour of the image, at a fixed luminance. Saturated pixels are grouped by hue
/// and the strongest group wins, so a blue shirt on a night background gives blue, not the
/// muddy average. Images with almost no colour give a neutral grey.
fn dominant_color(img: &DynamicImage) -> String {
    let small = img.resize_exact(32, 32, FilterType::Triangle).to_rgb8();
    let mut bins = [(0f64, [0f64; 3]); HUE_BINS];
    let mut mean = [0f64; 3];
    let mut n = 0f64;
    for p in small.pixels() {
        let rgb = [p[0], p[1], p[2]].map(|c| f64::from(c) / 255.0);
        for (m, c) in mean.iter_mut().zip(rgb) {
            *m += c;
        }
        n += 1.0;
        let max = rgb.iter().copied().fold(0.0, f64::max);
        let min = rgb.iter().copied().fold(1.0, f64::min);
        if max < 0.08 {
            continue;
        }
        let sat = (max - min) / max;
        let weight = sat * sat * max;
        let bin = (hue(rgb, max, min) / 360.0 * HUE_BINS as f64) as usize % HUE_BINS;
        bins[bin].0 += weight;
        for (acc, c) in bins[bin].1.iter_mut().zip(rgb) {
            *acc += c * weight;
        }
    }
    let total: f64 = bins.iter().map(|b| b.0).sum();
    let (weight, sum) = bins.iter().copied().fold((0.0, [0.0; 3]), |best, b| if b.0 > best.0 { b } else { best });
    // Average weight under 0.006 (saturation around 0.1): close to greyscale, no hue worth showing.
    let (rgb, target) = if total / n.max(1.0) < 0.006 || weight <= 0.0 {
        (mean.map(|c| c / n.max(1.0)), GREY_LUMINANCE)
    } else {
        (sum.map(|c| c / weight), TINT_LUMINANCE)
    };
    hex(at_luminance(rgb, target))
}

fn hue([r, g, b]: [f64; 3], max: f64, min: f64) -> f64 {
    let d = max - min;
    if d <= 0.0 {
        return 0.0;
    }
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h * 60.0
}

fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

fn to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn luminance(lin: [f64; 3]) -> f64 {
    0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2]
}

/// Scales the colour in linear light to `target` luminance, keeping its hue.
fn at_luminance(rgb: [f64; 3], target: f64) -> [f64; 3] {
    let lin = rgb.map(to_linear);
    let lum = luminance(lin);
    if lum <= 1e-6 {
        let grey = to_srgb(target);
        return [grey; 3];
    }
    let k = target / lum;
    lin.map(|c| to_srgb((c * k).min(1.0)))
}

fn hex(rgb: [f64; 3]) -> String {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, _| image::Rgb([if x < w / 2 { 255 } else { 0 }, 120, 40]));
        let mut out = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img).write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn makes_three_square_jpegs() {
        let cover = process(&png(800, 500)).unwrap();
        assert_eq!(cover.sizes.iter().map(|(s, _)| *s).collect::<Vec<_>>(), vec![64, 300, 640]);
        for (size, bytes) in &cover.sizes {
            let img = image::load_from_memory(bytes).unwrap();
            assert_eq!(img.dimensions(), (*size, *size));
        }
        assert!(cover.color.starts_with('#') && cover.color.len() == 7);
    }

    fn parse(hex: &str) -> [f64; 3] {
        [1, 3, 5].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap()) / 255.0)
    }

    fn contrast_with_white(hex: &str) -> f64 {
        1.05 / (luminance(parse(hex).map(to_linear)) + 0.05)
    }

    fn image(f: impl Fn(u32, u32) -> [u8; 3]) -> DynamicImage {
        DynamicImage::ImageRgb8(image::RgbImage::from_fn(64, 64, |x, y| image::Rgb(f(x, y))))
    }

    #[test]
    fn picks_the_vivid_colour_over_a_dark_background() {
        // A blue patch on a near-black background: the old average gave almost black.
        let img = image(|x, y| if (20..44).contains(&x) && (20..44).contains(&y) { [30, 60, 200] } else { [12, 12, 16] });
        let [r, g, b] = parse(&dominant_color(&img));
        assert!(b > r && b > g, "expected blue, got {r} {g} {b}");
        assert!(contrast_with_white(&dominant_color(&img)) >= 4.5);
    }

    #[test]
    fn the_biggest_vivid_area_wins() {
        let img = image(|x, _| if x < 40 { [200, 30, 30] } else { [30, 160, 40] });
        let [r, g, b] = parse(&dominant_color(&img));
        assert!(r > g && r > b, "expected red, got {r} {g} {b}");
    }

    #[test]
    fn greyscale_stays_neutral_and_readable() {
        for shade in [0u8, 128, 255] {
            let hex = dominant_color(&image(|_, _| [shade; 3]));
            let [r, g, b] = parse(&hex);
            assert!((r - g).abs() < 0.02 && (g - b).abs() < 0.02, "{hex} is not grey");
            assert!(contrast_with_white(&hex) >= 4.5, "{hex}");
        }
    }

    #[test]
    fn bright_colours_are_darkened_for_white_text() {
        for c in [[255, 230, 0], [0, 255, 255], [255, 120, 200]] {
            assert!(contrast_with_white(&dominant_color(&image(|_, _| c))) >= 4.5);
        }
    }

    #[test]
    fn rejects_garbage_and_tiny() {
        assert!(matches!(process(b"not an image"), Err(CoverError::Decode)));
        assert!(matches!(process(&png(20, 20)), Err(CoverError::TooSmall)));
    }
}
