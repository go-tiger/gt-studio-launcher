use std::collections::HashMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    synced: HashMap<String, HashMap<String, u32>>,
}

fn file(layout: &Layout) -> std::path::PathBuf {
    layout.root().join("synced-revisions.json")
}

fn load(layout: &Layout) -> Store {
    fs::read_to_string(file(layout))
        .ok()
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

fn save(layout: &Layout, store: &Store) -> Result<()> {
    let path = file(layout);
    fs::create_dir_all(layout.root()).at(layout.root())?;
    let part = path.with_extension("json.part");
    let json = serde_json::to_string_pretty(store).map_err(|e| Error::Other(e.to_string()))?;
    fs::write(&part, json).at(&part)?;
    fs::rename(&part, &path).at(&path)?;
    Ok(())
}

fn base(api_base: &str) -> String {
    api_base.trim_end_matches('/').to_string()
}

pub fn record(layout: &Layout, api_base: &str, slug: &str, revision: u32) -> Result<()> {
    let mut store = load(layout);
    let entry = store.synced.entry(base(api_base)).or_default();
    if entry.get(slug) == Some(&revision) {
        return Ok(());
    }
    entry.insert(slug.to_string(), revision);
    save(layout, &store)
}

pub fn all(layout: &Layout, api_base: &str) -> HashMap<String, u32> {
    load(layout)
        .synced
        .remove(&base(api_base))
        .unwrap_or_default()
}

pub fn known_or_installed(
    layout: &Layout,
    api_base: &str,
    slugs: &[String],
) -> HashMap<String, u32> {
    let mut known = all(layout, api_base);
    for slug in slugs {
        if known.contains_key(slug) {
            continue;
        }
        let installed = layout
            .game_dir(slug)
            .map(|dir| dir.join("mods").is_dir())
            .unwrap_or(false);
        if installed {
            known.insert(slug.clone(), 0);
        }
    }
    known
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> Layout {
        let dir =
            std::env::temp_dir().join(format!("gt-synced-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Layout::new(dir)
    }

    #[test]
    fn nothing_is_known_before_the_first_sync() {
        let layout = root("empty");
        assert!(all(&layout, "https://api").is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn remembers_the_latest_revision_per_server() {
        let layout = root("rev");
        record(&layout, "https://api", "a", 2).unwrap();
        record(&layout, "https://api", "b", 5).unwrap();
        record(&layout, "https://api", "a", 3).unwrap();
        let known = all(&layout, "https://api/");
        assert_eq!(known.get("a"), Some(&3));
        assert_eq!(known.get("b"), Some(&5));
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn servers_on_another_address_do_not_mix() {
        let layout = root("addr");
        record(&layout, "https://one", "a", 1).unwrap();
        assert!(all(&layout, "https://two").is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn broken_file_is_treated_as_unknown() {
        let layout = root("broken");
        fs::write(file(&layout), "{ not json").unwrap();
        assert!(all(&layout, "https://api").is_empty());
        record(&layout, "https://api", "a", 1).unwrap();
        assert_eq!(all(&layout, "https://api").get("a"), Some(&1));
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn installed_server_without_a_record_counts_as_behind() {
        let layout = root("installed");
        fs::create_dir_all(layout.game_dir("old").unwrap().join("mods")).unwrap();
        fs::create_dir_all(layout.game_dir("fresh").unwrap()).unwrap();
        record(&layout, "https://api", "kept", 4).unwrap();
        let slugs = ["old", "fresh", "kept", "missing"].map(String::from);
        let known = known_or_installed(&layout, "https://api", &slugs);
        assert_eq!(known.get("old"), Some(&0));
        assert_eq!(known.get("kept"), Some(&4));
        assert!(!known.contains_key("fresh"));
        assert!(!known.contains_key("missing"));
        fs::remove_dir_all(layout.root()).unwrap();
    }
}
