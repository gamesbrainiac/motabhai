//! Image attachments: their size, format and EXIF data, and thumbnails.
//!
//! An attachment is an image if its content (not its extension) is PNG,
//! JPEG, GIF or WebP. Its `width` and `height` are as it is displayed, after
//! the EXIF orientation, so a portrait photo stored sideways reports its
//! portrait size, and its thumbnails come out upright.
//!
//! # Thumbnails
//!
//! A template asks for one with `image.thumbnail(width, height, mode)`. The
//! request is a [`ThumbnailSpec`]; against a given image it resolves to a
//! [`Thumbnail`], the file to make. Modes:
//!
//! - `fit` (the default): as large as fits in `width` × `height`, keeping
//!   the aspect ratio. Either may be left out. Images are never enlarged.
//! - `crop`: exactly `width` × `height`, scaled to cover and then cut to the
//!   centre.
//! - `stretch`: exactly `width` × `height`, ignoring the aspect ratio.
//!
//! A thumbnail is served beside its image, named after it and its size:
//! `hero@320x240.jpg`, or `hero@320x320_crop.jpg` when cropped. Two
//! requests that come to the same pixels share one file.

use std::collections::BTreeMap;
use std::fmt;
use std::io::BufReader;
use std::path::Path;

use exif::{In, Tag};
use minijinja::value::Value as TemplateValue;

/// What motabhai knows about an image file.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct ImageInfo {
    /// The width as displayed, in pixels.
    pub width: u32,
    /// The height as displayed, in pixels.
    pub height: u32,
    /// `png`, `jpeg`, `gif` or `webp`.
    pub format: &'static str,
    /// The EXIF orientation, 1 to 8; 1 when there is none.
    pub orientation: u8,
    /// The EXIF data, if the file has any.
    pub exif: Option<Exif>,
}

/// Reads an image's header and EXIF data. `None` if the file is not an image
/// in a supported format.
#[must_use]
pub fn read_info(path: &Path) -> Option<ImageInfo> {
    let reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let format = match reader.format()? {
        image::ImageFormat::Png => "png",
        image::ImageFormat::Jpeg => "jpeg",
        image::ImageFormat::Gif => "gif",
        image::ImageFormat::WebP => "webp",
        _ => return None,
    };
    let (width, height) = reader.into_dimensions().ok()?;
    let exif = std::fs::File::open(path).ok().and_then(|file| {
        exif::Reader::new()
            .read_from_container(&mut BufReader::new(file))
            .ok()
    });
    let orientation = exif
        .as_ref()
        .and_then(|e| e.get_field(Tag::Orientation, In::PRIMARY))
        .and_then(|f| f.value.get_uint(0))
        .and_then(|o| u8::try_from(o).ok())
        .filter(|o| (1..=8).contains(o))
        .unwrap_or(1);
    let (width, height) = if orientation >= 5 {
        (height, width)
    } else {
        (width, height)
    };
    Some(ImageInfo {
        width,
        height,
        format,
        orientation,
        exif: exif.map(|e| Exif::from_exif(&e)),
    })
}

/// The EXIF fields templates see, each `none` when the file lacks it.
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct Exif {
    fields: BTreeMap<&'static str, ExifValue>,
}

/// One EXIF value.
#[derive(Debug, Clone, PartialEq)]
enum ExifValue {
    Text(String),
    Integer(i64),
    Float(f64),
}

/// The names templates read EXIF fields by.
pub const EXIF_FIELDS: [&str; 17] = [
    "altitude",
    "aperture",
    "artist",
    "camera_make",
    "camera_model",
    "copyright",
    "created_at",
    "description",
    "exposure_time",
    "f_num",
    "focal_length",
    "iso",
    "latitude",
    "lens_make",
    "lens_model",
    "longitude",
    "orientation",
];

impl Exif {
    fn from_exif(exif: &exif::Exif) -> Self {
        let field = |tag| exif.get_field(tag, In::PRIMARY);
        let text = |tag| {
            let field = field(tag)?;
            match &field.value {
                exif::Value::Ascii(parts) => {
                    let text = parts
                        .iter()
                        .map(|p| String::from_utf8_lossy(p).trim().to_owned())
                        .collect::<Vec<_>>()
                        .join(" ");
                    (!text.is_empty()).then_some(ExifValue::Text(text))
                }
                _ => None,
            }
        };
        let rational = |tag| match &field(tag)?.value {
            exif::Value::Rational(r) if !r.is_empty() && r[0].denom != 0 => Some(r[0].to_f64()),
            exif::Value::SRational(r) if !r.is_empty() && r[0].denom != 0 => Some(r[0].to_f64()),
            _ => None,
        };
        let float = |tag| rational(tag).map(|f| ExifValue::Float(round(f)));
        let integer = |tag| {
            field(tag)?
                .value
                .get_uint(0)
                .map(|n| ExifValue::Integer(i64::from(n)))
        };

        let mut fields = BTreeMap::new();
        let mut put = |name, value: Option<ExifValue>| {
            if let Some(value) = value {
                fields.insert(name, value);
            }
        };
        put("camera_make", text(Tag::Make));
        put("camera_model", text(Tag::Model));
        put("lens_make", text(Tag::LensMake));
        put("lens_model", text(Tag::LensModel));
        put("artist", text(Tag::Artist));
        put("copyright", text(Tag::Copyright));
        put("description", text(Tag::ImageDescription));
        put(
            "created_at",
            text(Tag::DateTimeOriginal)
                .or_else(|| text(Tag::DateTime))
                .and_then(|t| match t {
                    ExifValue::Text(t) => exif_datetime(&t).map(ExifValue::Text),
                    _ => None,
                }),
        );
        put("iso", integer(Tag::PhotographicSensitivity));
        put("orientation", integer(Tag::Orientation));
        put("f_num", float(Tag::FNumber));
        put("aperture", float(Tag::ApertureValue));
        put("focal_length", float(Tag::FocalLength));
        put(
            "exposure_time",
            match &field(Tag::ExposureTime).map(|f| &f.value) {
                Some(exif::Value::Rational(r)) if !r.is_empty() && r[0].denom != 0 => {
                    Some(ExifValue::Text(exposure(r[0].num, r[0].denom)))
                }
                _ => None,
            },
        );
        let coordinate = |value: Tag, reference: Tag, negative: &str| {
            let exif::Value::Rational(parts) = &field(value)?.value else {
                return None;
            };
            if parts.len() < 3 || parts.iter().any(|p| p.denom == 0) {
                return None;
            }
            let degrees = parts[0].to_f64() + parts[1].to_f64() / 60.0 + parts[2].to_f64() / 3600.0;
            let sign = match text(reference) {
                Some(ExifValue::Text(r)) if r.eq_ignore_ascii_case(negative) => -1.0,
                _ => 1.0,
            };
            Some(ExifValue::Float(round(sign * degrees)))
        };
        put(
            "latitude",
            coordinate(Tag::GPSLatitude, Tag::GPSLatitudeRef, "S"),
        );
        put(
            "longitude",
            coordinate(Tag::GPSLongitude, Tag::GPSLongitudeRef, "W"),
        );
        put(
            "altitude",
            rational(Tag::GPSAltitude).map(|a| {
                let below = field(Tag::GPSAltitudeRef)
                    .and_then(|f| f.value.get_uint(0))
                    .is_some_and(|r| r == 1);
                ExifValue::Float(round(if below { -a } else { a }))
            }),
        );
        Self { fields }
    }

    /// The fields as a template value: a map with every name in
    /// [`EXIF_FIELDS`], `none` where the file has no value.
    #[must_use]
    pub fn to_template(&self) -> TemplateValue {
        let map: BTreeMap<&str, TemplateValue> = EXIF_FIELDS
            .iter()
            .map(|name| {
                let value = match self.fields.get(name) {
                    Some(ExifValue::Text(t)) => TemplateValue::from(t.as_str()),
                    Some(ExifValue::Integer(i)) => TemplateValue::from(*i),
                    Some(ExifValue::Float(f)) => TemplateValue::from(*f),
                    None => TemplateValue::from(()),
                };
                (*name, value)
            })
            .collect();
        TemplateValue::from(map)
    }
}

/// Six decimal places: about 10 cm of latitude, and no float noise.
fn round(value: f64) -> f64 {
    (value * 1e6).round() / 1e6
}

/// `2026:11:29 10:30:00` as `2026-11-29T10:30:00`.
fn exif_datetime(text: &str) -> Option<String> {
    let (date, time) = text.trim().split_once(' ')?;
    let date = date.replace(':', "-");
    let iso = format!("{date}T{time}");
    motabhai_core::Value::parse_date(&iso).map(|_| iso)
}

/// An exposure time as photographers write it: `1/250`, or `2` seconds.
fn exposure(num: u32, denom: u32) -> String {
    if num == 0 {
        return "0".to_owned();
    }
    if num >= denom {
        let seconds = f64::from(num) / f64::from(denom);
        return format!("{}", round(seconds));
    }
    let n = (f64::from(denom) / f64::from(num)).round();
    format!("1/{n}")
}

/// How a thumbnail is fitted to the size asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Mode {
    /// Within the size, keeping the aspect ratio, never enlarged.
    Fit,
    /// Exactly the size, scaled to cover and cut to the centre.
    Crop,
    /// Exactly the size, ignoring the aspect ratio.
    Stretch,
}

impl Mode {
    /// The mode named `name`: `fit`, `crop` or `stretch`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "fit" => Self::Fit,
            "crop" => Self::Crop,
            "stretch" => Self::Stretch,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Fit => "fit",
            Self::Crop => "crop",
            Self::Stretch => "stretch",
        }
    }
}

/// A thumbnail as a template asked for it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ThumbnailSpec {
    /// The image's content path, such as `/blog/post/hero.jpg`.
    pub attachment: String,
    /// The width asked for, if any.
    pub width: Option<u32>,
    /// The height asked for, if any.
    pub height: Option<u32>,
    /// How to fit the image to it.
    pub mode: Mode,
}

impl ThumbnailSpec {
    /// The spec as one line, which is how dependencies store it:
    /// `fit 320x- /blog/post/hero.jpg`, with `-` for a size left out.
    #[must_use]
    pub fn key(&self) -> String {
        let size = |s: Option<u32>| s.map_or_else(|| "-".to_owned(), |s| s.to_string());
        format!(
            "{} {}x{} {}",
            self.mode.name(),
            size(self.width),
            size(self.height),
            self.attachment
        )
    }

    /// Parses a [`key`](Self::key).
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        let (mode, rest) = key.split_once(' ')?;
        let (size, attachment) = rest.split_once(' ')?;
        let (width, height) = size.split_once('x')?;
        let size = |s: &str| match s {
            "-" => Some(None),
            s => s.parse().ok().map(Some),
        };
        Some(Self {
            attachment: attachment.to_owned(),
            width: size(width)?,
            height: size(height)?,
            mode: Mode::parse(mode)?,
        })
    }

    /// Why this spec cannot be made, if it cannot: a mode that needs both
    /// sizes without them, no size at all, or a size of 0.
    #[must_use]
    pub fn problem(&self) -> Option<&'static str> {
        if self.width == Some(0) || self.height == Some(0) {
            return Some("a thumbnail must be at least 1 pixel wide and high");
        }
        match (self.mode, self.width, self.height) {
            (_, None, None) => Some("give a thumbnail a width, a height or both"),
            (Mode::Crop | Mode::Stretch, None, _) | (Mode::Crop | Mode::Stretch, _, None) => {
                Some("`crop` and `stretch` thumbnails need both a width and a height")
            }
            _ => None,
        }
    }

    /// The thumbnail this spec makes of an image of `info`'s size, served
    /// beside the image at `url_path`. `None` if the spec has a
    /// [`problem`](Self::problem).
    #[must_use]
    pub fn resolve(&self, info: &ImageInfo, url_path: &str) -> Option<Thumbnail> {
        if self.problem().is_some() {
            return None;
        }
        let (w, h) = (u64::from(info.width.max(1)), u64::from(info.height.max(1)));
        let (width, height, crop) = match (self.mode, self.width, self.height) {
            (Mode::Fit, width, height) => {
                // The largest scale that fits both limits, never above 1.
                let max_w = u64::from(width.unwrap_or(u32::MAX)).min(w);
                let max_h = u64::from(height.unwrap_or(u32::MAX)).min(h);
                // Rounded to the nearest pixel, and at least 1.
                let scale = |n: u64, d: u64| (2 * n + d) / (2 * d);
                if max_w * h <= max_h * w {
                    (max_w, scale(max_w * h, w).clamp(1, max_h), false)
                } else {
                    (scale(max_h * w, h).clamp(1, max_w), max_h, false)
                }
            }
            (mode, Some(width), Some(height)) => {
                let (width, height) = (u64::from(width), u64::from(height));
                // A crop to the image's own aspect ratio cuts nothing off.
                let crop = mode == Mode::Crop && width * h != height * w;
                (width, height, crop)
            }
            _ => return None,
        };
        let (width, height) = (u32::try_from(width).ok()?, u32::try_from(height).ok()?);
        let (dir, name) = url_path.rsplit_once('/').unwrap_or(("", url_path));
        let (stem, extension) = match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
            _ => (name, String::new()),
        };
        let suffix = if crop { "_crop" } else { "" };
        Some(Thumbnail {
            attachment: self.attachment.clone(),
            width,
            height,
            crop,
            url_path: format!("{dir}/{stem}@{width}x{height}{suffix}{extension}"),
        })
    }
}

/// A thumbnail file: an image scaled to a size, and cropped if `crop`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub struct Thumbnail {
    /// The image's content path.
    pub attachment: String,
    /// The thumbnail's width.
    pub width: u32,
    /// The thumbnail's height.
    pub height: u32,
    /// Whether the image is cut to the centre to fill the size, rather than
    /// scaled to it.
    pub crop: bool,
    /// Where the thumbnail is served, such as `/blog/post/hero@320x240.jpg`.
    pub url_path: String,
}

impl fmt::Display for Thumbnail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let crop = if self.crop { " cropped" } else { "" };
        write!(
            f,
            "{}x{}{crop} thumbnail of {}",
            self.width, self.height, self.attachment
        )
    }
}
