use std::fs;
use std::path::{Path, PathBuf};

pub const DIR_NAME: &str = "GT-Studio-Launcher";

pub fn resolve(legacy: &Path, preferred: &Path) -> PathBuf {
    if preferred.exists() || !legacy.exists() {
        return preferred.to_path_buf();
    }
    if let Some(parent) = preferred.parent()
        && fs::create_dir_all(parent).is_err()
    {
        return legacy.to_path_buf();
    }
    match fs::rename(legacy, preferred) {
        Ok(()) => preferred.to_path_buf(),
        Err(_) => legacy.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gt-dd-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn moves_the_old_folder_to_the_new_name_keeping_its_contents() {
        let root = temp("move");
        let legacy = root.join("dev.gotiger.launcher");
        let preferred = root.join(DIR_NAME);
        fs::create_dir_all(legacy.join("store/mods")).unwrap();
        fs::write(legacy.join("accounts.json"), "a").unwrap();
        fs::write(legacy.join("store/mods/x.jar"), "jar").unwrap();
        assert_eq!(resolve(&legacy, &preferred), preferred);
        assert!(!legacy.exists());
        assert_eq!(
            fs::read_to_string(preferred.join("accounts.json")).unwrap(),
            "a"
        );
        assert_eq!(
            fs::read_to_string(preferred.join("store/mods/x.jar")).unwrap(),
            "jar"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn leaves_everything_alone_when_the_new_folder_already_exists() {
        let root = temp("both");
        let legacy = root.join("old");
        let preferred = root.join("new");
        fs::create_dir_all(&legacy).unwrap();
        fs::create_dir_all(&preferred).unwrap();
        fs::write(legacy.join("accounts.json"), "old").unwrap();
        fs::write(preferred.join("accounts.json"), "new").unwrap();
        assert_eq!(resolve(&legacy, &preferred), preferred);
        assert_eq!(
            fs::read_to_string(legacy.join("accounts.json")).unwrap(),
            "old"
        );
        assert_eq!(
            fs::read_to_string(preferred.join("accounts.json")).unwrap(),
            "new"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn fresh_install_uses_the_new_folder_without_creating_the_old_one() {
        let root = temp("fresh");
        let legacy = root.join("old");
        let preferred = root.join("new");
        assert_eq!(resolve(&legacy, &preferred), preferred);
        assert!(!legacy.exists());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn falls_back_to_the_old_folder_when_it_cannot_be_moved() {
        let root = temp("fail");
        let legacy = root.join("old");
        fs::create_dir_all(&legacy).unwrap();
        let blocker = root.join("blocker");
        fs::write(&blocker, "file").unwrap();
        let preferred = blocker.join("new");
        assert_eq!(resolve(&legacy, &preferred), legacy);
        assert!(legacy.exists());
        fs::remove_dir_all(&root).unwrap();
    }
}
