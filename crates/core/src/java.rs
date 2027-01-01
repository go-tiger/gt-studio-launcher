use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Error, Result};

const MAX_DEPTH: usize = 4;
const MAX_FOUND: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JavaInstall {
    pub path: String,
    pub home: String,
    pub major: u32,
    pub version: String,
    pub vendor: String,
}

#[cfg(windows)]
const EXECUTABLES: [&str; 2] = ["javaw.exe", "java.exe"];
#[cfg(not(windows))]
const EXECUTABLES: [&str; 1] = ["java"];

pub fn parse_major(version: &str) -> Option<u32> {
    if !version.contains('.') {
        if let Some((major, _)) = version.split_once('u') {
            return major.parse().ok();
        }
        let digits: String = version.chars().take_while(char::is_ascii_digit).collect();
        return digits.parse().ok();
    }
    let mut parts = version.split('.');
    let mut major: u32 = parts.next()?.parse().ok()?;
    if major == 1 {
        major = parts.next()?.parse().ok()?;
    }
    Some(major)
}

pub fn parse_release(text: &str) -> Option<(String, String)> {
    let mut version = None;
    let mut vendor = String::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim();
        match key.trim() {
            "JAVA_VERSION" => version = Some(value.to_string()),
            "IMPLEMENTOR" if vendor.is_empty() => vendor = value.to_string(),
            _ => {}
        }
    }
    let version = version.filter(|value| !value.is_empty())?;
    Some((version, vendor))
}

fn executable_in(home: &Path) -> Option<PathBuf> {
    EXECUTABLES
        .iter()
        .map(|name| home.join("bin").join(name))
        .find(|path| path.is_file())
}

fn clean(path: &Path) -> String {
    let text = path.to_string_lossy().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

fn install_at(home: &Path) -> Option<JavaInstall> {
    let executable = executable_in(home)?;
    let release = fs::read_to_string(home.join("release")).ok()?;
    let (version, vendor) = parse_release(&release)?;
    let major = parse_major(&version)?;
    let home = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let executable = home.join("bin").join(executable.file_name()?);
    Some(JavaInstall {
        path: clean(&executable),
        home: clean(&home),
        major,
        version,
        vendor,
    })
}

fn scan(dir: &Path, depth: usize, found: &mut Vec<JavaInstall>) {
    if found.len() >= MAX_FOUND {
        return;
    }
    if let Some(install) = install_at(dir) {
        found.push(install);
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan(&path, depth - 1, found);
        }
    }
}

fn known_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let mut add = |path: PathBuf| {
        if !roots.contains(&path) {
            roots.push(path);
        }
    };
    let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
    #[cfg(windows)]
    {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
            if let Some(base) = env(var) {
                for name in [
                    "Java",
                    "Eclipse Adoptium",
                    "Eclipse Foundation",
                    "AdoptOpenJDK",
                    "Microsoft",
                    "Zulu",
                    "Amazon Corretto",
                    "BellSoft",
                    "Semeru",
                    "OpenJDK",
                    "RedHat",
                    "SapMachine",
                    "GraalVM",
                    "JetBrains",
                    "Android",
                ] {
                    add(base.join(name));
                }
            }
        }
        if let Some(local) = env("LOCALAPPDATA") {
            add(local.join("Programs"));
        }
        if let Some(roaming) = env("APPDATA") {
            add(roaming.join(".minecraft").join("runtime"));
        }
        if let Some(profile) = env("USERPROFILE") {
            add(profile.join(".jdks"));
        }
    }
    #[cfg(not(windows))]
    {
        add(PathBuf::from("/usr/lib/jvm"));
        add(PathBuf::from("/usr/java"));
        if let Some(home) = env("HOME") {
            add(home.join(".jdks"));
            add(home.join(".sdkman").join("candidates").join("java"));
            add(home.join(".local").join("jdk25"));
        }
    }
    roots
}

fn env_homes() -> Vec<PathBuf> {
    let mut homes = Vec::new();
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        homes.push(PathBuf::from(home));
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            if EXECUTABLES.iter().any(|name| dir.join(name).is_file())
                && let Some(parent) = dir.parent()
            {
                homes.push(parent.to_path_buf());
            }
        }
    }
    homes
}

pub fn detect() -> Vec<JavaInstall> {
    let mut found = Vec::new();
    for home in env_homes() {
        if let Some(install) = install_at(&home) {
            found.push(install);
        }
    }
    for root in known_roots() {
        scan(&root, MAX_DEPTH, &mut found);
    }
    dedupe(found)
}

pub fn dedupe(found: Vec<JavaInstall>) -> Vec<JavaInstall> {
    let mut by_home: BTreeMap<String, JavaInstall> = BTreeMap::new();
    for install in found {
        by_home
            .entry(install.home.to_lowercase())
            .or_insert(install);
    }
    let mut list: Vec<JavaInstall> = by_home.into_values().collect();
    list.sort_by(|a, b| {
        b.major
            .cmp(&a.major)
            .then_with(|| b.version.cmp(&a.version))
            .then_with(|| a.path.cmp(&b.path))
    });
    list
}

pub fn inspect(path: &str) -> Result<JavaInstall> {
    let trimmed = path.trim().trim_matches('"');
    if trimmed.is_empty() || trimmed.len() > 400 || trimmed.chars().any(char::is_control) {
        return Err(Error::Other("자바 경로가 올바르지 않습니다".to_string()));
    }
    let file = PathBuf::from(trimmed);
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let known = ["java", "javaw", "java.exe", "javaw.exe"];
    if !known.contains(&name.as_str()) || !file.is_file() {
        return Err(Error::Other(
            "java.exe 또는 javaw.exe 파일을 가리켜야 합니다".to_string(),
        ));
    }
    let home = file
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| Error::Other("자바 폴더를 찾지 못했습니다".to_string()))?;
    install_at(home).ok_or_else(|| {
        Error::Other(
            "이 폴더에서 자바 버전 정보(release 파일)를 읽지 못했습니다. JDK 또는 JRE 폴더의 bin 안 파일을 골라 주세요"
                .to_string(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_home(root: &Path, name: &str, release: &str) -> PathBuf {
        let home = root.join(name);
        fs::create_dir_all(home.join("bin")).unwrap();
        for executable in EXECUTABLES {
            fs::write(home.join("bin").join(executable), "x").unwrap();
        }
        fs::write(home.join("release"), release).unwrap();
        home
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gt-java-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_majors_from_every_version_style() {
        assert_eq!(parse_major("21.0.2"), Some(21));
        assert_eq!(parse_major("17"), Some(17));
        assert_eq!(parse_major("1.8.0_402"), Some(8));
        assert_eq!(parse_major("8u402"), Some(8));
        assert_eq!(parse_major("25-ea"), Some(25));
        assert_eq!(parse_major("abc"), None);
        assert_eq!(parse_major(""), None);
    }

    #[test]
    fn reads_version_and_vendor_from_a_release_file() {
        let text =
            "JAVA_VERSION=\"21.0.2\"\nIMPLEMENTOR=\"Eclipse Adoptium\"\nOS_NAME=\"Windows\"\n";
        assert_eq!(
            parse_release(text),
            Some(("21.0.2".to_string(), "Eclipse Adoptium".to_string()))
        );
        assert_eq!(parse_release("IMPLEMENTOR=\"x\"\n"), None);
        assert_eq!(
            parse_release("JAVA_VERSION=\"17\"\n"),
            Some(("17".to_string(), String::new()))
        );
    }

    #[test]
    fn finds_installs_in_nested_folders_and_skips_broken_ones() {
        let root = temp("scan");
        make_home(
            &root.join("Eclipse Adoptium"),
            "jdk-21.0.2",
            "JAVA_VERSION=\"21.0.2\"\nIMPLEMENTOR=\"Eclipse Adoptium\"\n",
        );
        make_home(
            &root.join("Java"),
            "jdk-1.8",
            "JAVA_VERSION=\"1.8.0_402\"\n",
        );
        make_home(&root.join("Broken"), "nolease", "");
        fs::create_dir_all(root.join("Empty").join("bin")).unwrap();
        let mut found = Vec::new();
        scan(&root, MAX_DEPTH, &mut found);
        let found = dedupe(found);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].major, 21);
        assert_eq!(found[0].vendor, "Eclipse Adoptium");
        assert_eq!(found[1].major, 8);
        assert!(found[0].path.contains("jdk-21.0.2"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn same_home_found_twice_is_listed_once() {
        let root = temp("dedupe");
        let home = make_home(&root, "jdk-17", "JAVA_VERSION=\"17.0.9\"\n");
        let one = install_at(&home).unwrap();
        let list = dedupe(vec![one.clone(), one]);
        assert_eq!(list.len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn inspect_accepts_only_java_executables_with_version_info() {
        let root = temp("inspect");
        let home = make_home(
            &root,
            "jdk-21",
            "JAVA_VERSION=\"21.0.1\"\nIMPLEMENTOR=\"Microsoft\"\n",
        );
        let executable = executable_in(&home).unwrap();
        let info = inspect(executable.to_str().unwrap()).unwrap();
        assert_eq!(info.major, 21);
        assert_eq!(info.vendor, "Microsoft");
        assert!(inspect(&format!("\"{}\"", executable.display())).is_ok());
        assert!(inspect("").is_err());
        assert!(inspect(home.join("release").to_str().unwrap()).is_err());
        assert!(
            inspect(
                root.join("missing")
                    .join("bin")
                    .join(EXECUTABLES[0])
                    .to_str()
                    .unwrap()
            )
            .is_err()
        );
        let bare = root.join("bare");
        fs::create_dir_all(bare.join("bin")).unwrap();
        fs::write(bare.join("bin").join(EXECUTABLES[0]), "x").unwrap();
        assert!(inspect(bare.join("bin").join(EXECUTABLES[0]).to_str().unwrap()).is_err());
        fs::remove_dir_all(&root).unwrap();
    }
}
