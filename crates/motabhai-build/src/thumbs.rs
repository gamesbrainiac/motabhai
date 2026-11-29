//! Making thumbnail files.

use std::io::Cursor;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageFormat};
use motabhai_core::{Error, Result};
use motabhai_render::{ImageInfo, Thumbnail};

/// The JPEG quality thumbnails are saved with.
const JPEG_QUALITY: u8 = 85;

/// Scales (and maybe crops) the image at `file` to `thumbnail`, upright, in
/// the image's own format. The result has no EXIF data.
pub(crate) fn make(file: &Path, info: &ImageInfo, thumbnail: &Thumbnail) -> Result<Vec<u8>> {
    let fail = |e: image::ImageError| Error::io(file, std::io::Error::other(e));
    let mut image = image::ImageReader::open(file)
        .map_err(|e| Error::io(file, e))?
        .with_guessed_format()
        .map_err(|e| Error::io(file, e))?
        .decode()
        .map_err(fail)?;
    if let Some(orientation) = Orientation::from_exif(info.orientation) {
        image.apply_orientation(orientation);
    }
    let (width, height) = (thumbnail.width, thumbnail.height);
    let scaled = if thumbnail.crop {
        image.resize_to_fill(width, height, FilterType::CatmullRom)
    } else {
        image.resize_exact(width, height, FilterType::CatmullRom)
    };
    encode(&scaled, info.format).map_err(fail)
}

fn encode(image: &DynamicImage, format: &str) -> image::ImageResult<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());
    match format {
        "jpeg" => {
            // JPEG has no alpha channel.
            let rgb = image.to_rgb8();
            rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY))?;
        }
        "gif" => image.write_to(&mut bytes, ImageFormat::Gif)?,
        "webp" => image.write_to(&mut bytes, ImageFormat::WebP)?,
        _ => image.write_to(&mut bytes, ImageFormat::Png)?,
    }
    Ok(bytes.into_inner())
}
