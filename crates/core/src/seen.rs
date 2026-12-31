use std::collections::{BTreeSet, HashMap};
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    seen: HashMap<String, BTreeSet<String>>,
}

fn file(layout: &Layout) -> std::path::PathBuf {
    layout.root().join("seen-servers.json")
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

pub fn key(api_base: &str, uuid: Option<&str>) -> String {
    format!("{}|{}", api_base.trim_end_matches('/'), uuid.unwrap_or("-"))
}

pub fn record(layout: &Layout, key: &str, slugs: &[String]) -> Result<Vec<String>> {
    let mut store = load(layout);
    let known = store.seen.get(key).cloned();
    let mut current = known.clone().unwrap_or_default();
    let fresh: Vec<String> = match &known {
        Some(known) => slugs
            .iter()
            .filter(|slug| !known.contains(*slug))
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    let before = current.len();
    current.extend(slugs.iter().cloned());
    if known.is_none() || current.len() != before {
        store.seen.insert(key.to_string(), current);
        save(layout, &store)?;
    }
    Ok(fresh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!("gt-seen-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Layout::new(dir)
    }

    fn slugs(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn first_run_only_records_without_announcing() {
        let layout = root("first");
        let k = key("https://api", Some("u"));
        assert!(record(&layout, &k, &slugs(&["a", "b"])).unwrap().is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn announces_only_servers_not_seen_before_and_only_once() {
        let layout = root("new");
        let k = key("https://api", Some("u"));
        record(&layout, &k, &slugs(&["a"])).unwrap();
        assert_eq!(record(&layout, &k, &slugs(&["a", "b"])).unwrap(), ["b"]);
        assert!(record(&layout, &k, &slugs(&["a", "b"])).unwrap().is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn a_server_that_disappears_and_returns_is_not_new_again() {
        let layout = root("gone");
        let k = key("https://api", None);
        record(&layout, &k, &slugs(&["a", "b"])).unwrap();
        record(&layout, &k, &slugs(&["a"])).unwrap();
        assert!(record(&layout, &k, &slugs(&["a", "b"])).unwrap().is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn accounts_and_addresses_are_tracked_separately() {
        let layout = root("keys");
        let a = key("https://api", Some("u1"));
        let b = key("https://api", Some("u2"));
        let c = key("https://other", Some("u1"));
        record(&layout, &a, &slugs(&["x"])).unwrap();
        assert!(record(&layout, &b, &slugs(&["x", "y"])).unwrap().is_empty());
        assert!(record(&layout, &c, &slugs(&["x", "y"])).unwrap().is_empty());
        assert_eq!(key("https://api/", None), key("https://api", None));
        fs::remove_dir_all(layout.root()).unwrap();
    }
}
