//! `motabhai new`: the starter site, embedded in the binary.

use std::fmt::Write as _;
use std::path::Path;

use motabhai_core::Error;

/// Every starter file as (path in the new site, contents). The files live in
/// `crates/motabhai/starter/`; `gitignore` is stored without its dot so it
/// does not apply to this repository.
const FILES: &[(&str, &str)] = &[
    (".gitignore", include_str!("../starter/gitignore")),
    ("motabhai.toml", include_str!("../starter/motabhai.toml")),
    (
        "models/page.toml",
        include_str!("../starter/models/page.toml"),
    ),
    (
        "models/blog.toml",
        include_str!("../starter/models/blog.toml"),
    ),
    (
        "models/blog-post.toml",
        include_str!("../starter/models/blog-post.toml"),
    ),
    (
        "content/index.md",
        include_str!("../starter/content/index.md"),
    ),
    (
        "content/about/index.md",
        include_str!("../starter/content/about/index.md"),
    ),
    (
        "content/blog/index.md",
        include_str!("../starter/content/blog/index.md"),
    ),
    (
        "content/blog/hello-world/index.md",
        include_str!("../starter/content/blog/hello-world/index.md"),
    ),
    (
        "templates/layout.html",
        include_str!("../starter/templates/layout.html"),
    ),
    (
        "templates/page.html",
        include_str!("../starter/templates/page.html"),
    ),
    (
        "templates/blog.html",
        include_str!("../starter/templates/blog.html"),
    ),
    (
        "templates/blog-post.html",
        include_str!("../starter/templates/blog-post.html"),
    ),
    (
        "databags/menu.toml",
        include_str!("../starter/databags/menu.toml"),
    ),
    (
        "assets/css/main.css",
        include_str!("../starter/assets/css/main.css"),
    ),
];

/// The placeholder in `motabhai.toml` replaced by the quoted site name.
const NAME_PLACEHOLDER: &str = "__SITE_NAME__";

/// Writes the starter site to `dir`, which must not exist or be empty. The
/// site is named after the directory.
pub fn create(dir: &Path) -> miette::Result<()> {
    let not_empty = dir.exists()
        && (!dir.is_dir()
            || std::fs::read_dir(dir)
                .map_err(|e| Error::io(dir, e))?
                .next()
                .is_some());
    if not_empty {
        return Err(Error::NotEmpty {
            dir: dir.to_path_buf(),
        }
        .into());
    }
    let absolute = std::path::absolute(dir).map_err(|e| Error::io(dir, e))?;
    let name = absolute
        .file_name()
        .map_or_else(|| "My site".into(), |n| n.to_string_lossy());
    for (path, text) in FILES {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let text = text.replace(NAME_PLACEHOLDER, &toml_string(&name));
        std::fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
    }
    println!("created {}", dir.display());
    println!("next: cd {} && motabhai build", dir.display());
    Ok(())
}

/// A TOML basic string.
fn toml_string(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for c in text.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            c if c.is_control() => {
                // Writing to a String cannot fail.
                let _ = write!(quoted, "\\u{:04X}", u32::from(c));
            }
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}
