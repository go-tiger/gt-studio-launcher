use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::auth::normalize_uuid;
use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;
use crate::skins::validate_png;

const MAX_ENTRIES: usize = 100;
const MAX_NAME_CHARS: usize = 40;
const DEFAULT_NAME: &str = "이름 없는 스킨";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibrarySkin {
    pub id: String,
    pub name: String,
    pub slim: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cape: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    skins: Vec<LibrarySkin>,
}

fn valid_uuid(uuid: &str) -> Result<String> {
    let id = normalize_uuid(uuid);
    if id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(id)
    } else {
        Err(Error::Other("계정 번호가 올바르지 않습니다".to_string()))
    }
}

fn valid_id(id: &str) -> Result<()> {
    if id.len() == 12 && id.chars().all(|c| c.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(Error::Other("스킨 번호가 올바르지 않습니다".to_string()))
    }
}

fn folder(layout: &Layout, uuid: &str) -> Result<PathBuf> {
    Ok(layout.root().join("skins").join(valid_uuid(uuid)?))
}

fn load(dir: &std::path::Path) -> Index {
    fs::read_to_string(dir.join("library.json"))
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

fn store(dir: &std::path::Path, index: &Index) -> Result<()> {
    fs::create_dir_all(dir).at(dir)?;
    let part = dir.join("library.json.part");
    let file = dir.join("library.json");
    let json = serde_json::to_string_pretty(index).map_err(|e| Error::Other(e.to_string()))?;
    fs::write(&part, json).at(&part)?;
    fs::rename(&part, &file).at(&file)?;
    Ok(())
}

fn clean_name(name: &str) -> String {
    let trimmed: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    let trimmed = trimmed.trim().to_string();
    if trimmed.is_empty() {
        DEFAULT_NAME.to_string()
    } else {
        trimmed
    }
}

fn clean_cape(cape: Option<String>) -> Option<String> {
    cape.filter(|id| {
        !id.is_empty()
            && id.len() <= 64
            && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

fn new_id(png: &[u8], name: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut hasher = Sha1::new();
    hasher.update(png);
    hasher.update(name.as_bytes());
    hasher.update(nanos.to_le_bytes());
    hasher
        .finalize()
        .iter()
        .take(6)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn list(layout: &Layout, uuid: &str) -> Result<Vec<LibrarySkin>> {
    Ok(load(&folder(layout, uuid)?).skins)
}

pub fn read(layout: &Layout, uuid: &str, id: &str) -> Result<Vec<u8>> {
    valid_id(id)?;
    let file = folder(layout, uuid)?.join(format!("{id}.png"));
    fs::read(&file).at(&file)
}

pub fn save(
    layout: &Layout,
    uuid: &str,
    id: Option<&str>,
    name: &str,
    slim: bool,
    cape: Option<String>,
    png: Option<&[u8]>,
) -> Result<LibrarySkin> {
    let dir = folder(layout, uuid)?;
    let mut index = load(&dir);
    let name = clean_name(name);
    let cape = clean_cape(cape);
    if let Some(bytes) = png {
        validate_png(bytes)?;
    }
    match id {
        Some(id) => {
            valid_id(id)?;
            let entry = index
                .skins
                .iter_mut()
                .find(|entry| entry.id == id)
                .ok_or_else(|| Error::Other("저장된 스킨을 찾지 못했습니다".to_string()))?;
            entry.name = name;
            entry.slim = slim;
            entry.cape = cape;
            let saved = entry.clone();
            if let Some(bytes) = png {
                let file = dir.join(format!("{id}.png"));
                fs::create_dir_all(&dir).at(&dir)?;
                fs::write(&file, bytes).at(&file)?;
            }
            store(&dir, &index)?;
            Ok(saved)
        }
        None => {
            let bytes = png.ok_or_else(|| Error::Other("스킨 파일을 골라 주세요".to_string()))?;
            if index.skins.len() >= MAX_ENTRIES {
                return Err(Error::Other(format!(
                    "스킨은 {MAX_ENTRIES}개까지 저장할 수 있어요"
                )));
            }
            let id = new_id(bytes, &name);
            fs::create_dir_all(&dir).at(&dir)?;
            let file = dir.join(format!("{id}.png"));
            fs::write(&file, bytes).at(&file)?;
            let entry = LibrarySkin {
                id,
                name,
                slim,
                cape,
            };
            index.skins.push(entry.clone());
            store(&dir, &index)?;
            Ok(entry)
        }
    }
}

pub fn remove(layout: &Layout, uuid: &str, id: &str) -> Result<()> {
    valid_id(id)?;
    let dir = folder(layout, uuid)?;
    let mut index = load(&dir);
    index.skins.retain(|entry| entry.id != id);
    store(&dir, &index)?;
    let file = dir.join(format!("{id}.png"));
    if file.exists() {
        fs::remove_file(&file).at(&file)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";

    fn png(height: u32) -> Vec<u8> {
        let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
        bytes.extend_from_slice(b"IHDR");
        bytes.extend_from_slice(&64u32.to_be_bytes());
        bytes.extend_from_slice(&height.to_be_bytes());
        bytes.resize(bytes.len() + 50, 0);
        bytes
    }

    fn layout() -> (tempfile_dir::Dir, Layout) {
        let dir = tempfile_dir::Dir::new();
        let layout = Layout::new(dir.path());
        (dir, layout)
    }

    mod tempfile_dir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};

        static COUNTER: AtomicUsize = AtomicUsize::new(0);

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Dir {
                let path = std::env::temp_dir().join(format!(
                    "gt-skin-lib-{}-{}",
                    std::process::id(),
                    COUNTER.fetch_add(1, Ordering::SeqCst)
                ));
                std::fs::create_dir_all(&path).unwrap();
                Dir(path)
            }

            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }

    #[test]
    fn saves_lists_reads_edits_and_removes() {
        let (_keep, layout) = layout();
        assert!(list(&layout, UUID).unwrap().is_empty());
        let first = save(
            &layout,
            UUID,
            None,
            "  내 스킨  ",
            true,
            Some("abc-1".into()),
            Some(&png(64)),
        )
        .unwrap();
        assert_eq!(first.name, "내 스킨");
        assert!(first.slim);
        let second = save(&layout, UUID, None, "", false, None, Some(&png(32))).unwrap();
        assert_eq!(second.name, DEFAULT_NAME);
        assert_eq!(list(&layout, UUID).unwrap().len(), 2);
        assert_eq!(read(&layout, UUID, &first.id).unwrap(), png(64));

        let edited = save(
            &layout,
            UUID,
            Some(&first.id),
            "바꾼 이름",
            false,
            None,
            None,
        )
        .unwrap();
        assert_eq!(edited.name, "바꾼 이름");
        assert!(!edited.slim);
        assert_eq!(read(&layout, UUID, &first.id).unwrap(), png(64));
        save(
            &layout,
            UUID,
            Some(&first.id),
            "바꾼 이름",
            false,
            None,
            Some(&png(32)),
        )
        .unwrap();
        assert_eq!(read(&layout, UUID, &first.id).unwrap(), png(32));

        remove(&layout, UUID, &first.id).unwrap();
        assert_eq!(list(&layout, UUID).unwrap().len(), 1);
        assert!(read(&layout, UUID, &first.id).is_err());
    }

    #[test]
    fn rejects_bad_input() {
        let (_keep, layout) = layout();
        assert!(save(&layout, UUID, None, "a", false, None, None).is_err());
        assert!(save(&layout, UUID, None, "a", false, None, Some(b"nope")).is_err());
        assert!(save(&layout, "../evil", None, "a", false, None, Some(&png(64))).is_err());
        assert!(read(&layout, UUID, "../../etc/pa").is_err());
        assert!(remove(&layout, UUID, "zzzzzzzzzzzz").is_err());
        assert!(save(&layout, UUID, Some("aaaaaaaaaaaa"), "a", false, None, None).is_err());
    }

    #[test]
    fn long_names_are_cut_and_odd_capes_dropped() {
        let (_keep, layout) = layout();
        let long = "가".repeat(100);
        let saved = save(
            &layout,
            UUID,
            None,
            &long,
            false,
            Some("../x".into()),
            Some(&png(64)),
        )
        .unwrap();
        assert_eq!(saved.name.chars().count(), MAX_NAME_CHARS);
        assert_eq!(saved.cape, None);
    }
}
