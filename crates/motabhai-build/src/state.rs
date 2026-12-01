//! Build state: what the last build of an output directory made, from what.
//!
//! One SQLite file per output directory, under `.motabhai/` in the project.
//! It holds each artifact's outputs and, for each of its inputs, the hash
//! the input had when the artifact was built.
//!
//! The file is a cache. A missing, unreadable or outdated one only makes the
//! next build a full one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use motabhai_core::{Error, Result};
use motabhai_render::Dependency;
use rusqlite::{Connection, OptionalExtension, params};

use crate::hash::Hash;

/// Bumped whenever the tables change, or what is stored in them means
/// something new; an older file is started afresh. Version 2: pages depend
/// on asset URLs rather than asset bytes. Version 3: a page's outputs list
/// the image files its render made after the page.
const SCHEMA_VERSION: i64 = 3;

const SCHEMA: &str = "
    CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL);
    CREATE TABLE artifacts (source TEXT PRIMARY KEY, outputs TEXT NOT NULL);
    CREATE TABLE inputs (
        source TEXT NOT NULL,
        kind TEXT NOT NULL,
        key TEXT NOT NULL,
        hash BLOB NOT NULL,
        PRIMARY KEY (source, kind, key)
    );
";

/// What an artifact was last built from.
#[derive(Debug)]
pub(crate) struct Stored {
    pub outputs: Vec<String>,
    /// `None` if an input could not be read back, which makes the artifact
    /// stale.
    pub inputs: Option<Vec<(Dependency, Hash)>>,
}

/// One artifact to store after it was rebuilt.
pub(crate) struct Fresh<'a> {
    pub source: String,
    pub outputs: &'a [String],
    pub inputs: Vec<(&'a Dependency, Hash)>,
}

#[derive(Debug)]
pub(crate) struct State {
    path: PathBuf,
    conn: Connection,
}

impl State {
    /// Opens the state at `path`, starting it afresh if it is missing, from
    /// another schema version, or not a database at all.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        // A damaged cache is thrown away, not reported.
        Self::try_open(path).or_else(|_| {
            let _ = std::fs::remove_file(path);
            Self::try_open(path).map_err(|e| sql_error(path, e))
        })
    }

    fn try_open(path: &Path) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != SCHEMA_VERSION {
            conn.execute_batch(
                "DROP TABLE IF EXISTS meta;
                 DROP TABLE IF EXISTS artifacts;
                 DROP TABLE IF EXISTS inputs;",
            )?;
            conn.execute_batch(SCHEMA)?;
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(Self {
            path: path.to_path_buf(),
            conn,
        })
    }

    /// The fingerprint the stored artifacts were built under, if any.
    pub fn fingerprint(&self) -> Result<Option<Hash>> {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'fingerprint'",
                [],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()
            .map(|value| value.and_then(|v| v.try_into().ok()))
            .map_err(|e| sql_error(&self.path, e))
    }

    /// Every stored artifact, by source key.
    pub fn load(&self) -> Result<HashMap<String, Stored>> {
        self.read().map_err(|e| sql_error(&self.path, e))
    }

    fn read(&self) -> rusqlite::Result<HashMap<String, Stored>> {
        let mut stored = HashMap::new();
        let mut artifacts = self.conn.prepare("SELECT source, outputs FROM artifacts")?;
        for row in artifacts.query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?)))? {
            let (source, outputs): (String, String) = row?;
            stored.insert(
                source,
                Stored {
                    outputs: outputs.split('\n').map(str::to_owned).collect(),
                    inputs: Some(Vec::new()),
                },
            );
        }
        let mut inputs = self
            .conn
            .prepare("SELECT source, kind, key, hash FROM inputs")?;
        let rows = inputs.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Vec<u8>>(3)?,
            ))
        })?;
        for row in rows {
            let (source, kind, key, hash) = row?;
            let Some(artifact) = stored.get_mut(&source) else {
                continue;
            };
            let input = Dependency::from_parts(&kind, &key).zip(Hash::try_from(hash).ok());
            match (input, artifact.inputs.as_mut()) {
                (Some(input), Some(inputs)) => inputs.push(input),
                _ => artifact.inputs = None,
            }
        }
        Ok(stored)
    }

    /// Every stored input as (source key, kind, key), without its hash.
    pub fn input_rows(&self) -> Result<Vec<(String, String, String)>> {
        let rows = || -> rusqlite::Result<Vec<(String, String, String)>> {
            let mut statement = self.conn.prepare("SELECT source, kind, key FROM inputs")?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect()
        };
        rows().map_err(|e| sql_error(&self.path, e))
    }

    /// Records a build: forgets artifacts that are no longer `planned`, and
    /// replaces what is stored for each `fresh` one.
    pub fn save(&mut self, fingerprint: &Hash, planned: &[String], fresh: &[Fresh]) -> Result<()> {
        self.write(fingerprint, planned, fresh)
            .map_err(|e| sql_error(&self.path, e))
    }

    fn write(
        &mut self,
        fingerprint: &Hash,
        planned: &[String],
        fresh: &[Fresh],
    ) -> rusqlite::Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('fingerprint', ?1)",
            params![fingerprint.as_slice()],
        )?;
        tx.execute_batch("CREATE TEMP TABLE planned (source TEXT PRIMARY KEY)")?;
        {
            let mut insert = tx.prepare("INSERT OR IGNORE INTO planned (source) VALUES (?1)")?;
            for source in planned {
                insert.execute(params![source])?;
            }
        }
        tx.execute_batch(
            "DELETE FROM artifacts WHERE source NOT IN (SELECT source FROM planned);
             DELETE FROM inputs WHERE source NOT IN (SELECT source FROM planned);
             DROP TABLE temp.planned;",
        )?;
        {
            let mut artifact =
                tx.prepare("INSERT OR REPLACE INTO artifacts (source, outputs) VALUES (?1, ?2)")?;
            let mut clear = tx.prepare("DELETE FROM inputs WHERE source = ?1")?;
            let mut input = tx.prepare(
                "INSERT OR REPLACE INTO inputs (source, kind, key, hash) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for f in fresh {
                artifact.execute(params![f.source, f.outputs.join("\n")])?;
                clear.execute(params![f.source])?;
                for (dependency, hash) in &f.inputs {
                    input.execute(params![
                        f.source,
                        dependency.kind(),
                        dependency.key(),
                        hash.as_slice()
                    ])?;
                }
            }
        }
        tx.commit()
    }
}

fn sql_error(path: &Path, error: rusqlite::Error) -> Error {
    Error::io(path, std::io::Error::other(error))
}
