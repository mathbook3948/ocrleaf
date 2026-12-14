use std::error::Error;
use std::fmt;
use std::fs;
use std::io::Cursor;
use std::path::Path;

use crate::image::GrayImage;

/// Why a page image could not be read or written.
#[derive(Debug)]
pub struct ImageError {
    message: String,
}

impl ImageError {
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ImageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for ImageError {}

/// Decodes an 8-bit grayscale PNG.
pub fn decode_png(bytes: &[u8]) -> Result<GrayImage, ImageError> {
    let mut reader = png::Decoder::new(Cursor::new(bytes))
        .read_info()
        .map_err(|error| ImageError::message(error.to_string()))?;
    let info = reader.info();
    if info.color_type != png::ColorType::Grayscale || info.bit_depth != png::BitDepth::Eight {
        return Err(ImageError::message("PNG is not 8-bit grayscale"));
    }
    let (width, height) = (info.width as usize, info.height as usize);
    let mut pixels = vec![0; width * height];
    reader
        .next_frame(&mut pixels)
        .map_err(|error| ImageError::message(error.to_string()))?;
    Ok(GrayImage {
        width,
        height,
        pixels,
    })
}

/// Encodes an 8-bit grayscale PNG with the same bytes on every platform.
pub fn encode_png(image: &GrayImage) -> Result<Vec<u8>, ImageError> {
    let too_large = |_| ImageError::message("image is too large for PNG");
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(
        &mut bytes,
        u32::try_from(image.width).map_err(too_large)?,
        u32::try_from(image.height).map_err(too_large)?,
    );
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::High);
    encoder.set_filter(png::Filter::Adaptive);
    let mut writer = encoder
        .write_header()
        .map_err(|error| ImageError::message(error.to_string()))?;
    writer
        .write_image_data(&image.pixels)
        .map_err(|error| ImageError::message(error.to_string()))?;
    writer
        .finish()
        .map_err(|error| ImageError::message(error.to_string()))?;
    Ok(bytes)
}

/// Reads an 8-bit grayscale PNG file.
pub fn read_png(path: &Path) -> Result<GrayImage, ImageError> {
    let bytes = fs::read(path)
        .map_err(|error| ImageError::message(format!("{}: {error}", path.display())))?;
    decode_png(&bytes).map_err(|error| ImageError::message(format!("{}: {error}", path.display())))
}

/// Writes an 8-bit grayscale PNG file.
pub fn write_png(path: &Path, image: &GrayImage) -> Result<(), ImageError> {
    fs::write(path, encode_png(image)?)
        .map_err(|error| ImageError::message(format!("{}: {error}", path.display())))
}

#[cfg(test)]
#[path = "png_file.test.rs"]
mod tests;
