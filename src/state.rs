//! Atomic JSON state persistence.

use crate::model::State;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// State store rooted at a directory (default /var/lib/pve-manager).
pub struct StateStore {
    dir: PathBuf,
}

impl StateStore {
    /// New store.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
    /// State file path.
    pub fn path(&self) -> PathBuf {
        self.dir.join("cluster.json")
    }
    /// Load or default.
    pub fn load(&self) -> io::Result<State> {
        match fs::read(self.path()) {
            Ok(b) => serde_json::from_slice(&b)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e),
        }
    }
    /// Atomic save (tmp + rename).
    pub fn save(&self, s: &State) -> io::Result<()> {
        fs::create_dir_all(&self.dir)?;
        let tmp = self.dir.join(".cluster.json.tmp");
        fs::write(
            &tmp,
            serde_json::to_vec_pretty(s).map_err(io::Error::other)?,
        )?;
        fs::rename(&tmp, self.path())
    }
}

/// Default state dir.
pub fn default_dir() -> PathBuf {
    Path::new("/var/lib/pve-manager").to_path_buf()
}
