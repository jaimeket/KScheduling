//! Reading picture files for element and scene images.

use std::io::Cursor;
use std::path::Path;

use ksched_core::Image;

use crate::IoError;

/// The largest picture file accepted (it is stored in the schedule file).
pub const MAX_BYTES: usize = 25 * 1024 * 1024;

/// What a picture file is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    /// `png` or `jpg`.
    pub ext: &'static str,
    pub width: u32,
    pub height: u32,
}

/// Checks that `bytes` is a PNG or JPEG that can be decoded, and reads its size.
pub fn inspect(bytes: &[u8]) -> Result<Info, IoError> {
    if bytes.len() > MAX_BYTES {
        return Err(IoError::Image(format!(
            "the picture is larger than {} MB",
            MAX_BYTES / 1024 / 1024
        )));
    }
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| IoError::Image(e.to_string()))?;
    let ext = match reader.format() {
        Some(image::ImageFormat::Png) => "png",
        Some(image::ImageFormat::Jpeg) => "jpg",
        _ => {
            return Err(IoError::Image(
                "only PNG and JPEG pictures are supported".into(),
            ));
        }
    };
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| IoError::Image(e.to_string()))?;
    // Decode fully once so a damaged file is refused now rather than when it is drawn.
    image::load_from_memory(bytes).map_err(|e| IoError::Image(e.to_string()))?;
    Ok(Info { ext, width, height })
}

/// A picture ready to store in a schedule.
pub fn from_bytes(name: &str, bytes: Vec<u8>) -> Result<Image, IoError> {
    let info = inspect(&bytes)?;
    Ok(Image::new(name, info.ext, bytes))
}

pub fn load_file(path: &Path) -> Result<Image, IoError> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    from_bytes(&name, std::fs::read(path)?)
}

/// A small valid PNG (for tests): `width` x `height` pixels of one colour.
pub fn test_png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let img = image::RgbImage::from_pixel(width, height, image::Rgb(rgb));
    img.write_to(&mut out, image::ImageFormat::Png)
        .expect("encodes a PNG");
    out.into_inner()
}

/// A small valid JPEG (for tests).
pub fn test_jpeg(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    let img = image::RgbImage::from_pixel(width, height, image::Rgb(rgb));
    img.write_to(&mut out, image::ImageFormat::Jpeg)
        .expect("encodes a JPEG");
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_and_jpeg_are_accepted_and_sized() {
        let png = inspect(&test_png(8, 4, [200, 10, 10])).unwrap();
        assert_eq!((png.ext, png.width, png.height), ("png", 8, 4));
        let jpg = inspect(&test_jpeg(6, 6, [10, 200, 10])).unwrap();
        assert_eq!((jpg.ext, jpg.width), ("jpg", 6));
    }

    #[test]
    fn other_or_damaged_files_are_refused() {
        assert!(inspect(b"GIF89a....").is_err());
        assert!(inspect(b"not a picture").is_err());
        let mut png = test_png(8, 8, [1, 2, 3]);
        png.truncate(png.len() / 2);
        assert!(inspect(&png).is_err(), "a truncated PNG");
    }

    #[test]
    fn the_hash_follows_the_bytes() {
        let a = from_bytes("a.png", test_png(4, 4, [9, 9, 9])).unwrap();
        let b = from_bytes("copy.png", test_png(4, 4, [9, 9, 9])).unwrap();
        let c = from_bytes("c.png", test_png(4, 4, [9, 9, 8])).unwrap();
        assert_eq!(a.hash, b.hash);
        assert_ne!(a.hash, c.hash);
    }
}
