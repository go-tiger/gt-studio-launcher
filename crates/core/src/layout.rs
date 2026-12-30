use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::paths::{is_safe_rel_path, is_safe_slug};

#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn main_dir(&self) -> PathBuf {
        self.root.join("main")
    }

    pub fn store_dir(&self) -> PathBuf {
        self.root.join("store")
    }

    pub fn tmp_dir(&self) -> PathBuf {
        self.store_dir().join(".tmp")
    }

    pub fn store_file(&self, store_path: &str) -> Result<PathBuf> {
        if !is_safe_rel_path(store_path) {
            return Err(Error::UnsafePath(store_path.to_string()));
        }
        Ok(self.store_dir().join(store_path))
    }

    pub fn game_dir(&self, slug: &str) -> Result<PathBuf> {
        if !is_safe_slug(slug) {
            return Err(Error::UnsafePath(slug.to_string()));
        }
        Ok(self.root.join("servers").join(slug).join("game"))
    }
}
