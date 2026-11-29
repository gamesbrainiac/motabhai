//! Embeds the admin's files in the binary.
//!
//! Writes `admin_files.rs` to `OUT_DIR`, which `src/admin/assets.rs` and
//! `src/admin/view/mod.rs` include:
//!
//! - `STATIC`: every file under `src/admin/static/` as `(path, bytes)`,
//!   with `/` separators, except Markdown notes and `css/`. The files in
//!   `css/` are joined in name order into one `admin.css`.
//! - `STATIC_VERSION`: a hash of all of them, which the admin puts in its
//!   static URLs so browsers may cache them until the files change.
//! - `TEMPLATES`: every `.html` file under `src/admin/templates/` as
//!   `(name, source)`.
//!
//! So a new screen, script or stylesheet only needs its file.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let admin = manifest.join("src/admin");
    let static_dir = admin.join("static");
    let templates_dir = admin.join("templates");
    println!("cargo::rerun-if-changed={}", static_dir.display());
    println!("cargo::rerun-if-changed={}", templates_dir.display());

    let mut statics: Vec<(String, PathBuf)> = files(&static_dir)
        .into_iter()
        .filter(|(name, path)| !name.starts_with("css/") && extension(path) != "md")
        .collect();

    let mut css = String::new();
    for (name, path) in files(&static_dir.join("css")) {
        if extension(&path) == "css" {
            let text = std::fs::read_to_string(&path).unwrap();
            let _ = writeln!(css, "/* {name} */\n{}", text.trim_end());
        }
    }
    let joined = out.join("admin.css");
    std::fs::write(&joined, css).unwrap();
    statics.push(("admin.css".to_owned(), joined));
    statics.sort();

    let mut hash = Fnv::default();
    let mut code = String::from("pub(crate) static STATIC: &[(&str, &[u8])] = &[\n");
    for (name, path) in &statics {
        // Each part prefixed with its length, so no two file sets hash the
        // same bytes.
        let bytes = std::fs::read(path).unwrap();
        hash.write(&(name.len() as u64).to_le_bytes());
        hash.write(name.as_bytes());
        hash.write(&(bytes.len() as u64).to_le_bytes());
        hash.write(&bytes);
        let _ = writeln!(
            code,
            "    ({name:?}, include_bytes!({:?})),",
            path.display().to_string()
        );
    }
    code.push_str("];\n\n");
    let _ = writeln!(
        code,
        "pub(crate) const STATIC_VERSION: &str = \"{:012x}\";\n",
        hash.0 & 0xffff_ffff_ffff
    );
    code.push_str("pub(crate) static TEMPLATES: &[(&str, &str)] = &[\n");
    // Only `.html` files, so a backup or merge leftover beside them is not
    // compiled as a template.
    for (name, path) in files(&templates_dir)
        .into_iter()
        .filter(|(_, path)| extension(path) == "html")
    {
        let _ = writeln!(
            code,
            "    ({name:?}, include_str!({:?})),",
            path.display().to_string()
        );
    }
    code.push_str("];\n");
    std::fs::write(out.join("admin_files.rs"), code).unwrap();
}

/// Every file under `dir`, as (path relative to `dir` with `/`, full path),
/// sorted by the relative path.
fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path.strip_prefix(dir).unwrap();
                let name = relative
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                if !name.starts_with('.') && !name.contains("/.") {
                    found.push((name, path));
                }
            }
        }
    }
    found.sort();
    found
}

/// A file's extension in lower case, or "".
fn extension(path: &Path) -> String {
    path.extension()
        .map_or_else(String::new, |e| e.to_string_lossy().to_ascii_lowercase())
}

/// 64-bit FNV-1a: stable across Rust versions, unlike `DefaultHasher`.
struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Fnv {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
}
