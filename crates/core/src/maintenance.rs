use std::fs;
use std::path::PathBuf;

use crate::error::{IoContext, Result};
use crate::layout::Layout;

pub fn screenshots_folder(layout: &Layout, slug: &str) -> Result<PathBuf> {
    let dir = layout.game_dir(slug)?.join("screenshots");
    fs::create_dir_all(&dir).at(&dir)?;
    Ok(dir)
}

pub fn clear_caches(layout: &Layout) -> Result<usize> {
    let mut removed = 0;
    let responses = layout.root().join("cache");
    if responses.is_dir() {
        for item in fs::read_dir(&responses).at(&responses)?.flatten() {
            if item.path().is_file() && fs::remove_file(item.path()).is_ok() {
                removed += 1;
            }
        }
    }
    let hashes = layout.root().join("hash-cache.json");
    if hashes.is_file() {
        fs::remove_file(&hashes).at(&hashes)?;
        removed += 1;
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!("gt-maint-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Layout::new(dir)
    }

    #[test]
    fn screenshots_folder_is_created_under_the_game_folder() {
        let layout = root("shots");
        let dir = screenshots_folder(&layout, "srv").unwrap();
        assert!(dir.is_dir());
        assert!(
            dir.ends_with("servers/srv/screenshots") || dir.ends_with("servers\\srv\\screenshots")
        );
        assert!(screenshots_folder(&layout, "../x").is_err());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn clearing_caches_removes_only_cache_files() {
        let layout = root("clear");
        fs::create_dir_all(layout.root().join("cache")).unwrap();
        fs::write(layout.root().join("cache/servers.json"), "{}").unwrap();
        fs::write(layout.root().join("cache/manifest-a.json"), "{}").unwrap();
        fs::write(layout.root().join("hash-cache.json"), "{}").unwrap();
        fs::write(layout.root().join("settings.json"), "{}").unwrap();
        fs::write(layout.root().join("accounts.json"), "{}").unwrap();
        fs::create_dir_all(layout.game_dir("srv").unwrap().join("mods")).unwrap();
        fs::write(layout.game_dir("srv").unwrap().join("mods/a.jar"), "x").unwrap();

        assert_eq!(clear_caches(&layout).unwrap(), 3);
        assert!(!layout.root().join("cache/servers.json").exists());
        assert!(!layout.root().join("hash-cache.json").exists());
        assert!(layout.root().join("settings.json").exists());
        assert!(layout.root().join("accounts.json").exists());
        assert!(layout.game_dir("srv").unwrap().join("mods/a.jar").exists());
        assert_eq!(clear_caches(&layout).unwrap(), 0);
        fs::remove_dir_all(layout.root()).unwrap();
    }
}
