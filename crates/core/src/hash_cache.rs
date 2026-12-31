use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::hash::{Sha1Bytes, file_sha1, parse_sha1, to_hex};
use crate::layout::Layout;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    size: u64,
    mtime_ns: u64,
    sha1: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    files: HashMap<String, Entry>,
}

pub struct HashCache {
    file: Option<PathBuf>,
    files: HashMap<String, Entry>,
    dirty: bool,
}

fn mtime_ns(meta: &fs::Metadata) -> Option<u64> {
    let nanos = meta
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_nanos();
    u64::try_from(nanos).ok()
}

fn key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl HashCache {
    pub fn load(layout: &Layout) -> HashCache {
        let file = layout.root().join("hash-cache.json");
        let stored: Stored = fs::read_to_string(&file)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        HashCache {
            file: Some(file),
            files: stored.files,
            dirty: false,
        }
    }

    pub fn in_memory() -> HashCache {
        HashCache {
            file: None,
            files: HashMap::new(),
            dirty: false,
        }
    }

    pub fn sha1(&mut self, path: &Path) -> io::Result<Sha1Bytes> {
        let meta = fs::metadata(path)?;
        let size = meta.len();
        let mtime = mtime_ns(&meta);
        let name = key(path);
        if let (Some(mtime), Some(entry)) = (mtime, self.files.get(&name))
            && entry.size == size
            && entry.mtime_ns == mtime
            && let Some(sha) = parse_sha1(&entry.sha1)
        {
            return Ok(sha);
        }
        let sha = file_sha1(path)?;
        self.remember_with(path, size, mtime, &sha);
        Ok(sha)
    }

    pub fn remember(&mut self, path: &Path, sha: &Sha1Bytes) {
        if let Ok(meta) = fs::metadata(path) {
            self.remember_with(path, meta.len(), mtime_ns(&meta), sha);
        }
    }

    fn remember_with(&mut self, path: &Path, size: u64, mtime: Option<u64>, sha: &Sha1Bytes) {
        let name = key(path);
        match mtime {
            Some(mtime_ns) => {
                self.files.insert(
                    name,
                    Entry {
                        size,
                        mtime_ns,
                        sha1: to_hex(sha),
                    },
                );
            }
            None => {
                self.files.remove(&name);
            }
        }
        self.dirty = true;
    }

    pub fn clear(&mut self) {
        if !self.files.is_empty() {
            self.files.clear();
            self.dirty = true;
        }
    }

    pub fn forget(&mut self, path: &Path) {
        if self.files.remove(&key(path)).is_some() {
            self.dirty = true;
        }
    }

    pub fn save(&mut self) {
        let Some(file) = &self.file else {
            return;
        };
        if !self.dirty {
            return;
        }
        let before = self.files.len();
        self.files.retain(|name, _| Path::new(name).is_file());
        let stored = Stored {
            files: self.files.clone(),
        };
        let _ = before;
        let Ok(json) = serde_json::to_string(&stored) else {
            return;
        };
        let part = file.with_extension("json.part");
        if fs::write(&part, json).is_ok() && fs::rename(&part, file).is_ok() {
            self.dirty = false;
        }
    }
}

impl Drop for HashCache {
    fn drop(&mut self) {
        self.save();
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::Duration;

    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gt-hc-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn set_mtime(path: &Path, secs: u64) {
        let file = File::options().write(true).open(path).unwrap();
        file.set_modified(UNIX_EPOCH + Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn unchanged_size_and_time_reuse_the_cached_hash() {
        let dir = temp("reuse");
        let path = dir.join("a.jar");
        fs::write(&path, b"aaaa").unwrap();
        set_mtime(&path, 1_000_000);
        let mut cache = HashCache::in_memory();
        let first = cache.sha1(&path).unwrap();
        fs::write(&path, b"bbbb").unwrap();
        set_mtime(&path, 1_000_000);
        assert_eq!(cache.sha1(&path).unwrap(), first);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_new_modified_time_or_size_forces_a_fresh_hash() {
        let dir = temp("fresh");
        let path = dir.join("a.jar");
        fs::write(&path, b"aaaa").unwrap();
        set_mtime(&path, 1_000_000);
        let mut cache = HashCache::in_memory();
        let first = cache.sha1(&path).unwrap();
        fs::write(&path, b"bbbb").unwrap();
        set_mtime(&path, 1_000_001);
        let second = cache.sha1(&path).unwrap();
        assert_ne!(second, first);
        assert_eq!(second, file_sha1(&path).unwrap());
        fs::write(&path, b"bbbbb").unwrap();
        set_mtime(&path, 1_000_001);
        assert_eq!(cache.sha1(&path).unwrap(), file_sha1(&path).unwrap());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn remember_skips_hashing_for_files_we_just_wrote() {
        let dir = temp("remember");
        let path = dir.join("a.jar");
        fs::write(&path, b"data").unwrap();
        let sha = file_sha1(&path).unwrap();
        let mut cache = HashCache::in_memory();
        cache.remember(&path, &sha);
        fs::write(&path, b"DATA").unwrap();
        set_mtime(&path, 5);
        assert_ne!(cache.sha1(&path).unwrap(), sha);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saves_to_disk_drops_missing_files_and_loads_back() {
        let root = temp("persist");
        let layout = Layout::new(&root);
        let keep = root.join("keep.jar");
        let gone = root.join("gone.jar");
        fs::write(&keep, b"k").unwrap();
        fs::write(&gone, b"g").unwrap();
        {
            let mut cache = HashCache::load(&layout);
            cache.sha1(&keep).unwrap();
            cache.sha1(&gone).unwrap();
        }
        fs::remove_file(&gone).unwrap();
        {
            let mut cache = HashCache::load(&layout);
            assert!(cache.files.contains_key(&key(&keep)));
            cache.forget(&root.join("nothing"));
            cache.dirty = true;
        }
        let cache = HashCache::load(&layout);
        assert!(cache.files.contains_key(&key(&keep)));
        assert!(!cache.files.contains_key(&key(&gone)));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_broken_cache_file_is_ignored() {
        let root = temp("broken");
        fs::write(root.join("hash-cache.json"), "not json").unwrap();
        let cache = HashCache::load(&Layout::new(&root));
        assert!(cache.files.is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
