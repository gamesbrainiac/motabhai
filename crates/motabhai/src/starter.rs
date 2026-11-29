//! `motabhai new`: the starter site, embedded in the binary.

use std::fmt::Write as _;
use std::path::Path;

use motabhai_core::Error;

/// Every starter file as (path in the new site, contents). The files live in
/// `crates/motabhai/starter/`; `gitignore` and `github/` are stored without
/// their dots so they do not apply to this repository.
const FILES: &[(&str, &str)] = &[
    (".gitignore", include_str!("../starter/gitignore")),
    (
        ".github/workflows/deploy.yml",
        include_str!("../starter/github/workflows/deploy.yml"),
    ),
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

/// The files `--tailwind` uses in place of those in [`FILES`] with the same
/// path. They live in `crates/motabhai/starter-tailwind/`.
const TAILWIND_FILES: &[(&str, &str)] = &[
    (
        "motabhai.toml",
        include_str!("../starter-tailwind/motabhai.toml"),
    ),
    (
        "assets/css/main.css",
        include_str!("../starter-tailwind/assets/css/main.css"),
    ),
    (
        "templates/layout.html",
        include_str!("../starter-tailwind/templates/layout.html"),
    ),
    (
        "templates/blog-post.html",
        include_str!("../starter-tailwind/templates/blog-post.html"),
    ),
];

/// A look for the starter site, chosen with `--theme`. A theme has its own
/// templates and stylesheet, and may change the models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Theme {
    /// A sidebar beside the content, post cards, the latest posts on the
    /// home page and a page for each tag, in coral, navy and cream.
    Coral,
}

impl Theme {
    /// The theme's files: those with a path in [`FILES`] replace them, and
    /// the rest are added.
    fn files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Coral => CORAL_FILES,
        }
    }
}

/// The files of `--theme coral`. They live in
/// `crates/motabhai/starter-coral/`.
const CORAL_FILES: &[(&str, &str)] = &[
    (
        "models/blog.toml",
        include_str!("../starter-coral/models/blog.toml"),
    ),
    (
        "assets/css/main.css",
        include_str!("../starter-coral/assets/css/main.css"),
    ),
    (
        "templates/layout.html",
        include_str!("../starter-coral/templates/layout.html"),
    ),
    (
        "templates/page.html",
        include_str!("../starter-coral/templates/page.html"),
    ),
    (
        "templates/blog.html",
        include_str!("../starter-coral/templates/blog.html"),
    ),
    (
        "templates/blog-post.html",
        include_str!("../starter-coral/templates/blog-post.html"),
    ),
    (
        "templates/card.html",
        include_str!("../starter-coral/templates/card.html"),
    ),
    (
        "templates/tag.html",
        include_str!("../starter-coral/templates/tag.html"),
    ),
];

/// The placeholder in `motabhai.toml` replaced by the quoted site name.
const NAME_PLACEHOLDER: &str = "__SITE_NAME__";

/// The placeholder in the Tailwind `motabhai.toml` replaced by
/// [`TAILWIND_VERSION`].
const VERSION_PLACEHOLDER: &str = "__TAILWIND_VERSION__";

/// The placeholder in the GitHub Actions workflow replaced by this
/// motabhai's version, the release it installs.
const MOTABHAI_VERSION_PLACEHOLDER: &str = "__MOTABHAI_VERSION__";

/// The Tailwind CSS version new sites pin: the latest release when this
/// version of motabhai was made.
pub const TAILWIND_VERSION: &str = "4.3.5";

/// Writes the starter site to `dir`, which must not exist or be empty. The
/// site is named after the directory. With `tailwind`, it is styled with
/// Tailwind CSS instead of a plain stylesheet; with a `theme`, it has that
/// theme's templates and stylesheet.
pub fn create(dir: &Path, tailwind: bool, theme: Option<Theme>) -> miette::Result<()> {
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
    let replacements = match theme {
        Some(theme) => theme.files(),
        None if tailwind => TAILWIND_FILES,
        None => &[],
    };
    let added = replacements
        .iter()
        .filter(|(path, _)| FILES.iter().all(|(p, _)| p != path));
    for (path, text) in FILES.iter().chain(added) {
        let text = replacements
            .iter()
            .find(|(p, _)| p == path)
            .map_or(*text, |(_, t)| t);
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        let text = text
            .replace(NAME_PLACEHOLDER, &toml_string(&name))
            .replace(VERSION_PLACEHOLDER, TAILWIND_VERSION)
            .replace(MOTABHAI_VERSION_PLACEHOLDER, env!("CARGO_PKG_VERSION"));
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
