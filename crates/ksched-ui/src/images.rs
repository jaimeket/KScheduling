//! Pictures as egui textures, decoded once and kept.

use std::collections::HashMap;

use egui::{ColorImage, TextureHandle, TextureOptions};

/// Thumbnails are decoded at most this many pixels on the long side.
const MAX_SIDE: u32 = 640;

#[derive(Default)]
pub struct ImageCache {
    textures: HashMap<String, Option<TextureHandle>>,
}

impl ImageCache {
    /// The texture for `key` (a hash or any stable id), decoding `data` the first time.
    /// `None` when the bytes are missing or cannot be decoded.
    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        data: &[u8],
    ) -> Option<TextureHandle> {
        if let Some(found) = self.textures.get(key) {
            return found.clone();
        }
        let handle = decode(data)
            .map(|img| ctx.load_texture(format!("picture-{key}"), img, TextureOptions::LINEAR));
        self.textures.insert(key.to_string(), handle.clone());
        handle
    }

    pub fn len(&self) -> usize {
        self.textures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}

/// Decodes PNG or JPEG bytes into an egui image, shrunk if it is very large.
pub fn decode(data: &[u8]) -> Option<ColorImage> {
    if data.is_empty() {
        return None;
    }
    let mut img = image::load_from_memory(data).ok()?;
    if img.width().max(img.height()) > MAX_SIDE {
        img = img.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle);
    }
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30]))
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn pictures_decode_and_big_ones_shrink() {
        let small = decode(&png(10, 6)).unwrap();
        assert_eq!(small.size, [10, 6]);
        let big = decode(&png(1600, 800)).unwrap();
        assert_eq!(big.size, [640, 320], "long side capped, aspect kept");
        assert!(decode(b"junk").is_none());
        assert!(decode(&[]).is_none());
    }

    #[test]
    fn the_cache_decodes_once_per_key() {
        let ctx = egui::Context::default();
        let mut cache = ImageCache::default();
        assert!(cache.texture(&ctx, "a", &png(4, 4)).is_some());
        // The same key does not decode again, even with different bytes.
        assert!(cache.texture(&ctx, "a", b"junk").is_some());
        assert!(cache.texture(&ctx, "b", b"junk").is_none());
        assert!(
            cache.texture(&ctx, "b", &png(4, 4)).is_none(),
            "a failure is remembered too"
        );
        assert_eq!(cache.len(), 2);
    }
}
