use std::fs;
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;
use crate::paths::is_safe_slug;

pub const MAX_SCREENSHOTS: usize = 300;
pub const MAX_IMAGE_BYTES: u64 = 40 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Screenshot {
    pub slug: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub modified: u64,
}

fn is_image(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
}

pub fn list(layout: &Layout) -> Vec<Screenshot> {
    let mut found = Vec::new();
    let servers = layout.root().join("servers");
    let Ok(read) = fs::read_dir(&servers) else {
        return found;
    };
    for server in read.flatten() {
        let slug = server.file_name().to_string_lossy().into_owned();
        if !is_safe_slug(&slug) {
            continue;
        }
        let Ok(files) = fs::read_dir(server.path().join("screenshots")) else {
            continue;
        };
        for file in files.flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Ok(meta) = file.metadata() else { continue };
            if !meta.is_file() || !is_image(&name) {
                continue;
            }
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            found.push(Screenshot {
                slug: slug.clone(),
                name,
                path: file.path().to_string_lossy().into_owned(),
                size: meta.len(),
                modified,
            });
        }
    }
    found.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
    found.truncate(MAX_SCREENSHOTS);
    found
}

pub fn read(layout: &Layout, slug: &str, name: &str) -> Result<Vec<u8>> {
    let clean = !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && !name.contains("..")
        && is_image(name);
    if !clean {
        return Err(Error::UnsafePath(name.to_string()));
    }
    let path = layout.game_dir(slug)?.join("screenshots").join(name);
    let meta = fs::metadata(&path).at(&path)?;
    if !meta.is_file() || meta.len() > MAX_IMAGE_BYTES {
        return Err(Error::Other("스크린샷 파일을 열 수 없습니다".to_string()));
    }
    fs::read(&path).at(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn root(name: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!("gt-shots-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Layout::new(dir)
    }

    fn put(layout: &Layout, slug: &str, name: &str, age_secs: u64) {
        let dir = layout.game_dir(slug).unwrap().join("screenshots");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, "img").unwrap();
        let time = SystemTime::now() - Duration::from_secs(age_secs);
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }

    #[test]
    fn lists_images_of_every_server_newest_first() {
        let layout = root("list");
        put(&layout, "a", "old.png", 5000);
        put(&layout, "b", "new.jpg", 10);
        put(&layout, "a", "mid.PNG", 100);
        put(&layout, "a", "notes.txt", 1);
        let shots = list(&layout);
        let names: Vec<&str> = shots.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["new.jpg", "mid.PNG", "old.png"]);
        assert_eq!(shots[0].slug, "b");
        assert!(shots[0].path.ends_with("new.jpg"));
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn empty_when_nothing_was_ever_taken() {
        let layout = root("none");
        assert!(list(&layout).is_empty());
        fs::create_dir_all(layout.game_dir("a").unwrap()).unwrap();
        assert!(list(&layout).is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn unsafe_folder_names_are_skipped() {
        let layout = root("unsafe");
        let dir = layout
            .root()
            .join("servers")
            .join("Bad Name")
            .join("screenshots");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("x.png"), "img").unwrap();
        assert!(list(&layout).is_empty());
        fs::remove_dir_all(layout.root()).unwrap();
    }

    #[test]
    fn reads_only_image_files_inside_the_screenshots_folder() {
        let layout = root("read");
        put(&layout, "a", "ok.png", 10);
        fs::write(layout.game_dir("a").unwrap().join("secret.png"), "nope").unwrap();
        fs::write(
            layout.game_dir("a").unwrap().join("screenshots/notes.txt"),
            "x",
        )
        .unwrap();
        assert_eq!(read(&layout, "a", "ok.png").unwrap(), b"img");
        for bad in [
            "../secret.png",
            "..\\secret.png",
            "a/ok.png",
            "notes.txt",
            "",
            "C:ok.png",
        ] {
            assert!(read(&layout, "a", bad).is_err(), "{bad}");
        }
        assert!(read(&layout, "../a", "ok.png").is_err());
        assert!(read(&layout, "a", "missing.png").is_err());
        fs::remove_dir_all(layout.root()).unwrap();
    }
}
