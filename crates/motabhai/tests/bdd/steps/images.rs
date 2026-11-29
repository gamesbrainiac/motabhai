//! Making images for scenarios, and checking built ones.
//!
//! `Given the image "x.png" of 40x30` writes a real image of that size, in
//! the format its extension names, with a gradient so that scaling and
//! cropping change its pixels. `with EXIF:` adds EXIF data to a JPEG.

use std::io::Cursor;
use std::path::Path;

use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use exif::experimental::Writer;
use exif::{Field, In, Rational, Tag, Value};

use super::build::built_path;
use super::rows;
use super::site::write_bytes;
use crate::SiteWorld;

fn gradient(width: u32, height: u32) -> image::RgbImage {
    image::RgbImage::from_fn(width, height, |x, y| {
        let r = u8::try_from(x * 255 / width.max(1)).unwrap();
        let g = u8::try_from(y * 255 / height.max(1)).unwrap();
        image::Rgb([r, g, 128])
    })
}

fn image_bytes(path: &str, width: u32, height: u32) -> Vec<u8> {
    encode(&gradient(width, height), path)
}

fn encode(image: &image::RgbImage, path: &str) -> Vec<u8> {
    let format = image::ImageFormat::from_path(path).expect("an image extension");
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

#[given(expr = "the image {string} of {int}x{int}")]
fn image(world: &mut SiteWorld, path: String, width: u32, height: u32) {
    write_bytes(world, &path, &image_bytes(&path, width, height));
}

#[when(expr = "the image {string} is now {int}x{int}")]
fn image_now(world: &mut SiteWorld, path: String, width: u32, height: u32) {
    image(world, path, width, height);
}

/// A JPEG with EXIF fields from a `| tag | value |` table. Text tags take
/// text; `ISO` and `Orientation` take a number; `FNumber` and
/// `FocalLength` a decimal; `ExposureTime` a fraction such as `1/250`;
/// `GPSLatitude` and `GPSLongitude` signed decimal degrees.
///
/// The size is the size stored in the file. With an `Orientation` of 3, 6
/// or 8, the pixels are stored turned so that, displayed as the orientation
/// says, the image is upright.
#[given(expr = "the image {string} of {int}x{int} with EXIF:")]
fn image_with_exif(world: &mut SiteWorld, step: &Step, path: String, width: u32, height: u32) {
    assert!(
        Path::new(&path).extension().is_some_and(|e| e == "jpg"),
        "EXIF is written into JPEG images"
    );
    let fields = exif_fields(step);
    let mut writer = Writer::new();
    for field in &fields {
        writer.push_field(field);
    }
    let mut tiff = Cursor::new(Vec::new());
    writer
        .write(&mut tiff, false)
        .expect("EXIF data could not be written");
    let tiff = tiff.into_inner();

    // An APP1 segment right after the JPEG's start-of-image marker.
    let orientation = rows(step, true)
        .into_iter()
        .find(|row| row[0] == "Orientation")
        .map_or(1, |row| row[1].parse::<u8>().unwrap());
    let stored = match orientation {
        3 => image::imageops::rotate180(&gradient(width, height)),
        6 => image::imageops::rotate270(&gradient(height, width)),
        8 => image::imageops::rotate90(&gradient(height, width)),
        _ => gradient(width, height),
    };
    let jpeg = encode(&stored, &path);
    let mut segment = b"Exif\0\0".to_vec();
    segment.extend_from_slice(&tiff);
    let length = u16::try_from(segment.len() + 2).expect("EXIF data too large");
    let mut bytes = jpeg[..2].to_vec();
    bytes.extend_from_slice(&[0xFF, 0xE1]);
    bytes.extend_from_slice(&length.to_be_bytes());
    bytes.extend_from_slice(&segment);
    bytes.extend_from_slice(&jpeg[2..]);
    write_bytes(world, &path, &bytes);
}

#[then(expr = "the built image {string} is {int}x{int}")]
fn built_image_is(world: &mut SiteWorld, path: String, width: u32, height: u32) {
    let dimensions = format!("{width}x{height}");
    let path = built_path(world, &path);
    let file = world.out_dir().join(&path);
    let image = image::open(&file).unwrap_or_else(|e| panic!("cannot read {path}: {e}"));
    let actual = format!("{}x{}", image.width(), image.height());
    assert_eq!(actual, dimensions, "the size of {path}");
}

/// Whether the top-left pixel of a built image is darker than its
/// bottom-right one, as in every image `Given the image` makes, so a
/// rotated or flipped thumbnail shows.
#[then(expr = "the built image {string} is upright")]
fn built_image_upright(world: &mut SiteWorld, path: String) {
    let path = built_path(world, &path);
    let image = image::open(world.out_dir().join(&path)).unwrap().to_rgb8();
    let first = image.get_pixel(0, 0);
    let last = image.get_pixel(image.width() - 1, image.height() - 1);
    assert!(
        first[0] < last[0] && first[1] < last[1],
        "{path} is not upright: {first:?} at the top left, {last:?} at the bottom right"
    );
}

/// The EXIF fields of a `| tag | value |` table.
fn exif_fields(step: &Step) -> Vec<Field> {
    let mut fields = Vec::new();
    for row in rows(step, true) {
        let (tag, value) = (row[0].as_str(), row[1].as_str());
        let ascii = |tag| Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Ascii(vec![value.as_bytes().to_vec()]),
        };
        let rational = |tag, r: Vec<Rational>| Field {
            tag,
            ifd_num: In::PRIMARY,
            value: Value::Rational(r),
        };
        let decimal = |v: &str| {
            let f: f64 = v.parse().unwrap();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let num = (f.abs() * 1000.0).round() as u32;
            Rational { num, denom: 1000 }
        };
        let degrees = |v: &str| {
            let f: f64 = v.parse::<f64>().unwrap().abs();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let whole = f.trunc() as u32;
            let minutes = (f - f.trunc()) * 60.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let seconds = ((minutes - minutes.trunc()) * 60.0 * 100.0).round() as u32;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let minutes = minutes.trunc() as u32;
            vec![
                Rational {
                    num: whole,
                    denom: 1,
                },
                Rational {
                    num: minutes,
                    denom: 1,
                },
                Rational {
                    num: seconds,
                    denom: 100,
                },
            ]
        };
        match tag {
            "Make" => fields.push(ascii(Tag::Make)),
            "Model" => fields.push(ascii(Tag::Model)),
            "LensModel" => fields.push(ascii(Tag::LensModel)),
            "Artist" => fields.push(ascii(Tag::Artist)),
            "DateTimeOriginal" => fields.push(ascii(Tag::DateTimeOriginal)),
            "ISO" => fields.push(Field {
                tag: Tag::PhotographicSensitivity,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![value.parse().unwrap()]),
            }),
            "Orientation" => fields.push(Field {
                tag: Tag::Orientation,
                ifd_num: In::PRIMARY,
                value: Value::Short(vec![value.parse().unwrap()]),
            }),
            "FNumber" => fields.push(rational(Tag::FNumber, vec![decimal(value)])),
            "FocalLength" => fields.push(rational(Tag::FocalLength, vec![decimal(value)])),
            "ExposureTime" => {
                let (num, denom) = value.split_once('/').unwrap_or((value, "1"));
                fields.push(rational(
                    Tag::ExposureTime,
                    vec![Rational {
                        num: num.parse().unwrap(),
                        denom: denom.parse().unwrap(),
                    }],
                ));
            }
            "GPSLatitude" | "GPSLongitude" => {
                let latitude = tag == "GPSLatitude";
                let negative = value.starts_with('-');
                let reference = match (latitude, negative) {
                    (true, false) => "N",
                    (true, true) => "S",
                    (false, false) => "E",
                    (false, true) => "W",
                };
                let (value_tag, ref_tag) = if latitude {
                    (Tag::GPSLatitude, Tag::GPSLatitudeRef)
                } else {
                    (Tag::GPSLongitude, Tag::GPSLongitudeRef)
                };
                fields.push(Field {
                    tag: value_tag,
                    ifd_num: In::PRIMARY,
                    value: Value::Rational(degrees(value)),
                });
                fields.push(Field {
                    tag: ref_tag,
                    ifd_num: In::PRIMARY,
                    value: Value::Ascii(vec![reference.as_bytes().to_vec()]),
                });
            }
            other => panic!("the EXIF step does not know the tag {other:?}"),
        }
    }
    fields
}
