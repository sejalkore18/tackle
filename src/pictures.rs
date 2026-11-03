use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::ImageEncoder as _;
use serde::{Deserialize, Serialize};
use std::{
    io::Cursor,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_PIXELS: usize = 20_000_000;
const MAX_PNG: usize = 8 * 1024 * 1024;
const MAX_ENCODED: usize = MAX_PNG.div_ceil(3) * 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}

fn dimensions(width: usize, height: usize) -> Result<(), String> {
    if width == 0
        || height == 0
        || width > 8192
        || height > 8192
        || width.saturating_mul(height) > MAX_PIXELS
    {
        return Err(
            "This picture is too large. Use an image up to 8192 pixels per side and 20 megapixels."
                .into(),
        );
    }
    Ok(())
}

impl Picture {
    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<Self, String> {
        dimensions(width, height)?;
        if rgba.len() != width * height * 4 {
            return Err("Could not read the copied picture.".into());
        }
        let mut png = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png)
            .write_image(
                rgba,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| format!("Could not encode picture: {e}"))?;
        if png.len() > MAX_PNG {
            return Err(
                "This picture is too large to save. Use a smaller image (up to 8 MB as PNG)."
                    .into(),
            );
        }
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        Ok(Self {
            id: format!("{time:x}-{:x}", SEQUENCE.fetch_add(1, Ordering::Relaxed)),
            width: width as u32,
            height: height as u32,
            png_base64: STANDARD.encode(png),
        })
    }
    fn png_bytes(&self) -> Result<Vec<u8>, String> {
        if self.png_base64.len() > MAX_ENCODED {
            return Err("Saved picture exceeds the size limit.".into());
        }
        let bytes = STANDARD
            .decode(&self.png_base64)
            .map_err(|_| "Saved picture is not valid base64.".to_string())?;
        if bytes.len() > MAX_PNG {
            return Err("Saved picture exceeds the size limit.".into());
        }
        Ok(bytes)
    }
    fn validated_png(&self) -> Result<Vec<u8>, String> {
        dimensions(self.width as usize, self.height as usize)?;
        if self.id.is_empty() {
            return Err("Saved picture is missing its identifier.".into());
        }
        let bytes = self.png_bytes()?;
        let size = image::ImageReader::with_format(Cursor::new(&bytes), image::ImageFormat::Png)
            .into_dimensions()
            .map_err(|e| format!("Could not read saved picture: {e}"))?;
        if size != (self.width, self.height) {
            return Err("Saved picture dimensions do not match its data.".into());
        }
        Ok(bytes)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.validated_png().map(|_| ())
    }
    pub fn rgba(&self) -> Result<Vec<u8>, String> {
        let mut reader = image::ImageReader::with_format(
            Cursor::new(self.validated_png()?),
            image::ImageFormat::Png,
        );
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        reader
            .decode()
            .map(|im| im.into_rgba8().into_raw())
            .map_err(|e| format!("Could not display picture: {e}"))
    }
}

pub fn validate(pictures: &[Picture]) -> Result<(), String> {
    if pictures.len() > 8
        || pictures.iter().map(|p| p.png_base64.len()).sum::<usize>() > 32 * 1024 * 1024
    {
        return Err("An issue can contain up to 8 pictures (24 MB of PNG data in total).".into());
    }
    let mut ids = std::collections::HashSet::new();
    for picture in pictures {
        if !ids.insert(&picture.id) {
            return Err("Duplicate picture identifier.".into());
        }
        picture.validate()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_rejects_invalid_metadata_and_encoded_data() {
        let original = Picture::from_rgba(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]).unwrap();
        let mut invalid = Vec::new();
        let mut picture = original.clone();
        picture.id.clear();
        invalid.push(picture);
        let mut picture = original.clone();
        picture.width = 0;
        invalid.push(picture);
        let mut picture = original.clone();
        picture.width = 1; // Legal dimensions that disagree with the PNG header.
        invalid.push(picture);
        let mut picture = original.clone();
        picture.png_base64 = "invalid base64!".into();
        invalid.push(picture);
        let mut picture = original;
        picture.png_base64 = STANDARD.encode(b"not a PNG");
        invalid.push(picture);

        for picture in invalid {
            let error = picture.validate().unwrap_err();
            assert_eq!(picture.rgba().unwrap_err(), error);
        }
    }
}
