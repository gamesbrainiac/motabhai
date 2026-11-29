//! Locating a project on disk and loading its config.

use std::path::{Path, PathBuf};

use crate::config::{CONFIG_FILE, Config, THEMES_DIR};
use crate::error::{Error, Result};

/// A site project: its root directory and validated config.
#[derive(Debug, Clone)]
pub struct Project {
    root: PathBuf,
    config: Config,
}

impl Project {
    /// Finds the project containing `start` by walking up to the nearest
    /// directory that holds a `motabhai.toml`, then loads it.
    pub fn discover(start: &Path) -> Result<Self> {
        let start = absolute(start)?;
        let root = find_root(&start).ok_or(Error::ProjectNotFound { start })?;
        Self::load(&root)
    }

    /// Loads the project rooted at `path`, which is either the project
    /// directory or its `motabhai.toml`. No upward search is done.
    pub fn open(path: &Path) -> Result<Self> {
        let path = absolute(path)?;
        let root = if path.is_file() {
            path.parent().map_or_default(Path::to_path_buf)
        } else {
            path
        };
        if !root.join(CONFIG_FILE).is_file() {
            return Err(Error::NoConfig { dir: root });
        }
        Self::load(&root)
    }

    fn load(root: &Path) -> Result<Self> {
        let config = Config::load(&root.join(CONFIG_FILE))?;
        Ok(Self {
            root: root.to_path_buf(),
            config,
        })
    }

    /// The project root: the directory holding `motabhai.toml`.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The path of `motabhai.toml`.
    #[must_use]
    pub fn config_path(&self) -> PathBuf {
        self.root.join(CONFIG_FILE)
    }

    /// The validated site config.
    #[must_use]
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The directory of the theme in use, relative to the root with `/`
    /// on every platform, such as `themes/plain`.
    #[must_use]
    pub fn theme_path(&self) -> Option<String> {
        let theme = self.config.project.theme.as_ref()?;
        Some(format!("{THEMES_DIR}/{theme}"))
    }

    /// The directory of the theme in use.
    #[must_use]
    pub fn theme_dir(&self) -> Option<PathBuf> {
        let theme = self.config.project.theme.as_ref()?;
        Some(self.root.join(THEMES_DIR).join(theme))
    }
}

/// Returns the nearest ancestor of `start`, including `start` itself, that
/// contains a `motabhai.toml`.
#[must_use]
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(CONFIG_FILE).is_file())
        .map(Path::to_path_buf)
}

fn absolute(path: &Path) -> Result<PathBuf> {
    std::path::absolute(path).map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures")
            .join(name)
    }

    #[test]
    fn discovers_root_from_a_subdirectory() {
        let site = fixture("site");
        let project = Project::discover(&site.join("content/blog")).unwrap();
        assert_eq!(
            project.root().canonicalize().unwrap(),
            site.canonicalize().unwrap()
        );
        assert_eq!(project.config().project.name, "Fixture Site");
    }

    #[test]
    fn open_accepts_the_config_file_itself() {
        let project = Project::open(&fixture("site").join(CONFIG_FILE)).unwrap();
        assert_eq!(project.config().project.name, "Fixture Site");
    }

    #[test]
    fn open_rejects_a_directory_without_config() {
        let err = Project::open(&fixture("site").join("content")).unwrap_err();
        assert!(matches!(err, Error::NoConfig { .. }), "{err:?}");
    }

    #[test]
    fn discover_fails_outside_any_project() {
        // The filesystem root is assumed not to hold a motabhai.toml.
        let root = Path::new("/");
        assert!(find_root(root).is_none());
        assert!(matches!(
            Project::discover(root),
            Err(Error::ProjectNotFound { .. })
        ));
    }
}
