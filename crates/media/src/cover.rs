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

fn dominant_color(img: &DynamicImage) -> String {
    let small = img.resize_exact(16, 16, FilterType::Triangle).to_rgb8();
    let (mut r, mut g, mut b, mut n) = (0u64, 0u64, 0u64, 0u64);
    for p in small.pixels() {
        r += u64::from(p[0]);
        g += u64::from(p[1]);
        b += u64::from(p[2]);
        n += 1;
    }
    // Darken to ~45% so white text on the tint keeps 4.5:1 contrast.
    let scale = |c: u64| ((c / n.max(1)) as f64 * 0.45).round() as u8;
    format!("#{:02X}{:02X}{:02X}", scale(r), scale(g), scale(b))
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

    #[test]
    fn rejects_garbage_and_tiny() {
        assert!(matches!(process(b"not an image"), Err(CoverError::Decode)));
        assert!(matches!(process(&png(20, 20)), Err(CoverError::TooSmall)));
    }
}
