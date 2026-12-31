use std::collections::HashMap;
use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::layout::Layout;

pub const SERVICE: &str = "GT-Studio-Launcher";
pub const CHUNK_CHARS: usize = 1000;

pub trait RawStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>>;
    fn set(&self, key: &str, value: &str) -> Result<()>;
    fn delete(&self, key: &str) -> Result<()>;
}

pub struct SecretStore {
    raw: Box<dyn RawStore>,
    chunk_chars: usize,
}

impl SecretStore {
    pub fn new(raw: Box<dyn RawStore>, chunk_chars: usize) -> Self {
        SecretStore {
            raw,
            chunk_chars: chunk_chars.max(1),
        }
    }

    pub fn open(layout: &Layout) -> Self {
        SecretStore::new(default_raw(layout), CHUNK_CHARS)
    }

    pub fn open_legacy(layout: &Layout) -> Self {
        SecretStore::new(legacy_raw(layout), CHUNK_CHARS)
    }

    pub fn get(&self, name: &str) -> Result<Option<String>> {
        let Some(count) = self.raw.get(name)? else {
            return Ok(None);
        };
        let count: usize = count
            .parse()
            .map_err(|_| Error::Auth(format!("저장된 비밀 값이 손상되었습니다: {name}")))?;
        let mut value = String::new();
        for index in 0..count {
            let part = self
                .raw
                .get(&chunk_key(name, index))?
                .ok_or_else(|| Error::Auth(format!("저장된 비밀 값의 일부가 없습니다: {name}")))?;
            value.push_str(&part);
        }
        Ok(Some(value))
    }

    pub fn set(&self, name: &str, value: &str) -> Result<()> {
        let chunks = split_chars(value, self.chunk_chars);
        let old_count = self.stored_count(name);
        for (index, part) in chunks.iter().enumerate() {
            self.raw.set(&chunk_key(name, index), part)?;
        }
        self.raw.set(name, &chunks.len().to_string())?;
        for index in chunks.len()..old_count {
            self.raw.delete(&chunk_key(name, index))?;
        }
        Ok(())
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        let count = self.stored_count(name);
        self.raw.delete(name)?;
        for index in 0..count {
            self.raw.delete(&chunk_key(name, index))?;
        }
        Ok(())
    }

    fn stored_count(&self, name: &str) -> usize {
        self.raw
            .get(name)
            .ok()
            .flatten()
            .and_then(|count| count.parse().ok())
            .unwrap_or(0)
    }
}

fn chunk_key(name: &str, index: usize) -> String {
    format!("{name}#{index}")
}

fn split_chars(value: &str, size: usize) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    if chars.is_empty() {
        return vec![String::new()];
    }
    chars
        .chunks(size)
        .map(|part| part.iter().collect())
        .collect()
}

#[derive(Default)]
pub struct MemoryStore {
    values: Mutex<HashMap<String, String>>,
}

impl MemoryStore {
    pub fn len(&self) -> usize {
        self.values.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self.values.lock().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    }
}

impl RawStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<String>> {
        Ok(self.values.lock().unwrap().get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.values
            .lock()
            .unwrap()
            .insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<()> {
        self.values.lock().unwrap().remove(key);
        Ok(())
    }
}

impl<T: RawStore + ?Sized> RawStore for std::sync::Arc<T> {
    fn get(&self, key: &str) -> Result<Option<String>> {
        (**self).get(key)
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        (**self).set(key, value)
    }

    fn delete(&self, key: &str) -> Result<()> {
        (**self).delete(key)
    }
}

#[cfg(windows)]
pub struct KeyringStore {
    suffix: &'static str,
}

#[cfg(windows)]
impl KeyringStore {
    pub fn current() -> Self {
        KeyringStore { suffix: "" }
    }

    pub fn legacy() -> Self {
        KeyringStore {
            suffix: ".dev.gotiger.launcher",
        }
    }

    fn entry(&self, key: &str) -> Result<keyring_core::Entry> {
        static READY: std::sync::OnceLock<std::result::Result<(), String>> =
            std::sync::OnceLock::new();
        READY
            .get_or_init(|| {
                windows_native_keyring_store::Store::new()
                    .map(|store| keyring_core::set_default_store(store))
                    .map_err(|e| e.to_string())
            })
            .clone()
            .map_err(|e| Error::Auth(format!("자격 증명 관리자를 열지 못했습니다: {e}")))?;
        let target = format!("{key}{}", self.suffix);
        let modifiers = std::collections::HashMap::from([("target", target.as_str())]);
        keyring_core::Entry::new_with_modifiers(SERVICE, key, &modifiers)
            .map_err(|e| Error::Auth(format!("자격 증명 관리자를 열지 못했습니다: {e}")))
    }
}

#[cfg(windows)]
impl RawStore for KeyringStore {
    fn get(&self, key: &str) -> Result<Option<String>> {
        match self.entry(key)?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error::Auth(format!("자격 증명 관리자 읽기 실패: {e}"))),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        self.entry(key)?
            .set_password(value)
            .map_err(|e| Error::Auth(format!("자격 증명 관리자 쓰기 실패: {e}")))
    }

    fn delete(&self, key: &str) -> Result<()> {
        match self.entry(key)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::Auth(format!("자격 증명 관리자 삭제 실패: {e}"))),
        }
    }
}

#[cfg(not(windows))]
pub struct FileStore {
    dir: std::path::PathBuf,
}

#[cfg(not(windows))]
impl FileStore {
    pub fn new(dir: std::path::PathBuf) -> Self {
        FileStore { dir }
    }

    fn path(&self, key: &str) -> Result<std::path::PathBuf> {
        let safe = key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, ':' | '#' | '-' | '_' | '.'));
        if !safe || key.contains("..") {
            return Err(Error::UnsafePath(key.to_string()));
        }
        Ok(self.dir.join(key.replace(':', "_").replace('#', "_n")))
    }
}

#[cfg(not(windows))]
impl RawStore for FileStore {
    fn get(&self, key: &str) -> Result<Option<String>> {
        use crate::error::IoContext;
        let path = self.path(key)?;
        match std::fs::read_to_string(&path) {
            Ok(value) => Ok(Some(value)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e).at(&path),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<()> {
        use crate::error::IoContext;
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::create_dir_all(&self.dir).at(&self.dir)?;
        let path = self.path(key)?;
        let part = path.with_extension("part");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&part)
            .at(&part)?;
        file.write_all(value.as_bytes()).at(&part)?;
        drop(file);
        std::fs::rename(&part, &path).at(&path)?;
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<()> {
        use crate::error::IoContext;
        let path = self.path(key)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e).at(&path),
        }
    }
}

#[cfg(windows)]
fn default_raw(_layout: &Layout) -> Box<dyn RawStore> {
    Box::new(KeyringStore::current())
}

#[cfg(windows)]
fn legacy_raw(_layout: &Layout) -> Box<dyn RawStore> {
    Box::new(KeyringStore::legacy())
}

#[cfg(not(windows))]
fn default_raw(layout: &Layout) -> Box<dyn RawStore> {
    Box::new(FileStore::new(layout.root().join("secrets")))
}

#[cfg(not(windows))]
fn legacy_raw(layout: &Layout) -> Box<dyn RawStore> {
    default_raw(layout)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    fn store(chunk: usize) -> (SecretStore, Arc<MemoryStore>) {
        let raw = Arc::new(MemoryStore::default());
        (SecretStore::new(Box::new(raw.clone()), chunk), raw)
    }

    #[test]
    fn splits_long_values_and_joins_them_back() {
        let (store, raw) = store(10);
        let value = "a".repeat(35);
        store.set("name", &value).unwrap();
        assert_eq!(raw.len(), 5);
        assert_eq!(store.get("name").unwrap(), Some(value));
    }

    #[test]
    fn keeps_every_stored_piece_within_the_limit() {
        let (store, raw) = store(1000);
        store.set("name", &"x".repeat(2600)).unwrap();
        for index in 0..3 {
            let part = raw.get(&chunk_key("name", index)).unwrap().unwrap();
            assert!(part.chars().count() <= 1000);
        }
    }

    #[test]
    fn handles_multibyte_characters_on_boundaries() {
        let (store, _) = store(3);
        let value = "가나다라마바사";
        store.set("name", value).unwrap();
        assert_eq!(store.get("name").unwrap().as_deref(), Some(value));
    }

    #[test]
    fn removes_stale_pieces_when_value_shrinks() {
        let (store, raw) = store(10);
        store.set("name", &"a".repeat(50)).unwrap();
        store.set("name", "short").unwrap();
        assert_eq!(raw.len(), 2);
        assert_eq!(store.get("name").unwrap().as_deref(), Some("short"));
    }

    #[test]
    fn delete_removes_everything() {
        let (store, raw) = store(10);
        store.set("name", &"a".repeat(50)).unwrap();
        store.delete("name").unwrap();
        assert!(raw.is_empty());
        assert_eq!(store.get("name").unwrap(), None);
    }

    #[test]
    fn empty_value_round_trips() {
        let (store, _) = store(10);
        store.set("name", "").unwrap();
        assert_eq!(store.get("name").unwrap().as_deref(), Some(""));
    }

    #[test]
    fn missing_piece_is_an_error() {
        let (store, raw) = store(10);
        store.set("name", &"a".repeat(30)).unwrap();
        raw.delete(&chunk_key("name", 1)).unwrap();
        assert!(store.get("name").is_err());
    }
}
