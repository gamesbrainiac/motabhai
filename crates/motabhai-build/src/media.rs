//! What the admin's media library needs from the build: which pages use
//! an attachment, and small previews of images.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::Path;

use image::ImageFormat;
use image::imageops::FilterType;
use image::metadata::Orientation;
use motabhai_core::{Error, Project, Result};
use motabhai_render::read_info;

use crate::state::State;

/// The longest side of a media library thumbnail, in pixels.
const PREVIEW_EDGE: u32 = 240;

/// Bumped when how previews are made changes, so cached ones are not reused.
const PREVIEW_VERSION: &str = "1";

/// The pages that read each attachment when they were last built into
/// `output_dir`: attachment content path (such as `/blog/post/hero.jpg`) to
/// the keys of those records, sorted. `None` when there is no build state
/// for `output_dir` (nothing has been built), which is not the same as
/// "used by nothing".
///
/// # Errors
///
/// If the state file cannot be read.
pub fn attachment_users(
    project: &Project,
    output_dir: &Path,
) -> Result<Option<BTreeMap<String, Vec<String>>>> {
    let path = crate::state_path(project, output_dir);
    if !path.is_file() {
        return Ok(None);
    }
    let state = State::open(&path)?;
    let mut users: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (source, kind, key) in state.input_rows()? {
        if kind != "attachment" {
            continue;
        }
        if let Some(record) = page_key(&source) {
            users.entry(key).or_default().insert(record);
        }
    }
    Ok(Some(
        users
            .into_iter()
            .map(|(attachment, pages)| (attachment, pages.into_iter().collect()))
            .collect(),
    ))
}

/// The record key a stored source names, when it is a page of a record
/// (`page <key>` or `page <key> <n>`).
fn page_key(source: &str) -> Option<String> {
    let rest = source.strip_prefix("page ")?;
    // A paginated page's key ends with a space and its number.
    match rest.rsplit_once(' ') {
        Some((key, number)) if number.bytes().all(|b| b.is_ascii_digit()) => Some(key.to_owned()),
        _ => Some(rest.to_owned()),
    }
}

/// A preview image made for the admin.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Preview {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
}

/// A small preview of the image `file`, made once and kept under
/// `.motabhai/` in the project, named after the file's content, so a
/// changed file gets a new one. `None` when `file` is not an image motabhai
/// can read.
///
/// # Errors
///
/// If the preview cannot be made.
pub fn preview(project: &Project, file: &Path) -> Result<Option<Preview>> {
    let Some(info) = read_info(file) else {
        return Ok(None);
    };
    let bytes = std::fs::read(file).map_err(|e| Error::io(file, e))?;
    let mut hasher = blake3::Hasher::new();
    hasher.update(PREVIEW_VERSION.as_bytes());
    hasher.update(&bytes);
    let name = format!("{}.png", hasher.finalize().to_hex());
    let dir = project.root().join(crate::STATE_DIR).join("previews");
    let cached = dir.join(&name);
    if let Ok(bytes) = std::fs::read(&cached) {
        return Ok(Some(Preview {
            bytes,
            content_type: "image/png",
        }));
    }
    let fail = |e: image::ImageError| Error::io(file, std::io::Error::other(e));
    let mut image = image::load_from_memory(&bytes).map_err(fail)?;
    if let Some(orientation) = Orientation::from_exif(info.orientation) {
        image.apply_orientation(orientation);
    }
    let scaled = if image.width() > PREVIEW_EDGE || image.height() > PREVIEW_EDGE {
        image.resize(PREVIEW_EDGE, PREVIEW_EDGE, FilterType::CatmullRom)
    } else {
        image
    };
    let mut out = Cursor::new(Vec::new());
    scaled.write_to(&mut out, ImageFormat::Png).map_err(fail)?;
    let out = out.into_inner();
    // The cache is a convenience: failing to keep a preview is not an error.
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(&cached, &out);
    }
    Ok(Some(Preview {
        bytes: out,
        content_type: "image/png",
    }))
}
