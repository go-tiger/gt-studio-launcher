use std::collections::HashMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

const MAX_PER_BASE: usize = 500;
const MAX_NAME_CHARS: usize = 80;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    names: HashMap<String, HashMap<String, String>>,
}

fn file(layout: &Layout) -> std::path::PathBuf {
    layout.root().join("server-names.json")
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

fn base_key(api_base: &str) -> String {
    api_base.trim_end_matches('/').to_string()
}

pub fn remember(
    layout: &Layout,
    api_base: &str,
    servers: &[(String, String)],
) -> HashMap<String, String> {
    let mut store = load(layout);
    let known = store.names.entry(base_key(api_base)).or_default();
    let mut changed = false;
    for (slug, name) in servers {
        let name: String = name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME_CHARS)
            .collect();
        if slug.is_empty() || name.trim().is_empty() {
            continue;
        }
        if known.get(slug) != Some(&name)
            && (known.len() < MAX_PER_BASE || known.contains_key(slug))
        {
            known.insert(slug.clone(), name);
            changed = true;
        }
    }
    let result = known.clone();
    if changed {
        let _ = save(layout, &store);
    }
    result
}

pub fn names(layout: &Layout, api_base: &str) -> HashMap<String, String> {
    load(layout)
        .names
        .remove(&base_key(api_base))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(name: &str) -> (std::path::PathBuf, Layout) {
        let root = std::env::temp_dir().join(format!("gt-names-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        (root.clone(), Layout::new(root))
    }

    fn pair(slug: &str, name: &str) -> (String, String) {
        (slug.to_string(), name.to_string())
    }

    #[test]
    fn remembers_names_and_keeps_deleted_servers() {
        let (root, layout) = layout("keep");
        remember(
            &layout,
            "https://a.test",
            &[pair("s1", "첫 서버"), pair("s2", "둘째")],
        );
        let after = remember(&layout, "https://a.test/", &[pair("s2", "둘째 새 이름")]);
        assert_eq!(after.get("s1").map(String::as_str), Some("첫 서버"));
        assert_eq!(after.get("s2").map(String::as_str), Some("둘째 새 이름"));
        assert_eq!(names(&layout, "https://a.test").len(), 2);
        assert!(names(&layout, "https://other.test").is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn ignores_empty_names_and_cleans_controls() {
        let (root, layout) = layout("clean");
        let saved = remember(
            &layout,
            "https://a.test",
            &[pair("s1", "  "), pair("", "x"), pair("s2", "a\nb")],
        );
        assert_eq!(saved.len(), 1);
        assert_eq!(saved.get("s2").map(String::as_str), Some("ab"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unreadable_file_means_no_names() {
        let (root, layout) = layout("bad");
        fs::write(root.join("server-names.json"), "not json").unwrap();
        assert!(names(&layout, "https://a.test").is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
