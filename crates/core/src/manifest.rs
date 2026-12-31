use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::hash::parse_sha1;
use crate::paths::{is_safe_rel_path, is_safe_slug};

pub const SUPPORTED_FORMAT: u32 = 1;
pub const MAX_FILE_BYTES: u64 = u32::MAX as u64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerStatus {
    #[default]
    Open,
    Preparing,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub format_version: u32,
    pub revision: u32,
    pub published_at: String,
    pub server: ManifestServer,
    pub game: ManifestGame,
    pub memory: ManifestMemory,
    pub managed_dirs: Vec<String>,
    pub files: Vec<ManifestFile>,
    #[serde(default)]
    pub status: ServerStatus,
    #[serde(default)]
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestServer {
    pub slug: String,
    pub name: String,
    pub description: Option<String>,
    pub notice: Option<String>,
    pub icon_url: Option<String>,
    pub background_url: Option<String>,
    pub address: Option<String>,
    pub discord_url: Option<String>,
    pub homepage_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestGame {
    pub minecraft_version: String,
    pub loader: ManifestLoader,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestLoader {
    #[serde(rename = "type")]
    pub kind: LoaderKind,
    pub version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Fabric,
    Forge,
    NeoForge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestMemory {
    pub min_mb: Option<u32>,
    pub max_mb: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestFile {
    pub path: String,
    pub store_path: String,
    pub file_name: String,
    pub size: u64,
    pub sha1: String,
    pub url: String,
    pub requirement: Requirement,
    pub overwrite: Overwrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Requirement {
    Required,
    OptionalOn,
    OptionalOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Overwrite {
    Always,
    Once,
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Manifest> {
        let manifest: Manifest =
            serde_json::from_str(json).map_err(|e| Error::Manifest(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn validate(&self) -> Result<()> {
        if self.format_version != SUPPORTED_FORMAT {
            return Err(Error::UnsupportedFormat(self.format_version));
        }
        if !is_safe_slug(&self.server.slug) {
            return Err(Error::UnsafePath(self.server.slug.clone()));
        }
        for dir in &self.managed_dirs {
            if !is_safe_rel_path(dir) {
                return Err(Error::UnsafePath(dir.clone()));
            }
        }
        let mut paths = HashSet::new();
        let mut store_sha: std::collections::HashMap<String, &str> = Default::default();
        for file in &self.files {
            if !is_safe_rel_path(&file.path) {
                return Err(Error::UnsafePath(file.path.clone()));
            }
            if !is_safe_rel_path(&file.store_path) {
                return Err(Error::UnsafePath(file.store_path.clone()));
            }
            if parse_sha1(&file.sha1).is_none() {
                return Err(Error::Manifest(format!("sha1 형식 오류: {}", file.path)));
            }
            if file.size > MAX_FILE_BYTES {
                return Err(Error::Manifest(format!(
                    "파일이 너무 큽니다(4GB 초과): {}",
                    file.path
                )));
            }
            if !(file.url.starts_with("https://") || file.url.starts_with("http://")) {
                return Err(Error::Manifest(format!("주소 형식 오류: {}", file.path)));
            }
            if !paths.insert(file.path.to_lowercase()) {
                return Err(Error::Manifest(format!("경로가 겹칩니다: {}", file.path)));
            }
            if let Some(previous) = store_sha.insert(file.store_path.to_lowercase(), &file.sha1)
                && previous != file.sha1
            {
                return Err(Error::Manifest(format!(
                    "같은 저장 경로에 다른 파일이 있습니다: {}",
                    file.store_path
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(path: &str, store: &str, sha: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"revision":2,"publishedAt":"2026-12-30T00:00:00.000Z",
"server":{{"slug":"m1-test","name":"t","description":null,"notice":null,"iconUrl":null,"backgroundUrl":null,"address":null,"discordUrl":null,"homepageUrl":null}},
"game":{{"minecraftVersion":"26.3","loader":{{"type":"neoforge","version":"26.3.0.119"}}}},
"memory":{{"minMb":null,"maxMb":null}},"managedDirs":["mods"],
"files":[{{"path":"{path}","storePath":"{store}","fileName":"a.jar","size":3,"sha1":"{sha}","url":"https://example.com/a.jar","requirement":"required","overwrite":"always"}}]}}"#
        )
    }

    const SHA: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    #[test]
    fn parses_valid() {
        let m = Manifest::parse(&sample("mods/a.jar", "mods/a/a.jar", SHA)).unwrap();
        assert_eq!(m.game.loader.kind, LoaderKind::NeoForge);
        assert_eq!(m.files[0].requirement, Requirement::Required);
    }

    #[test]
    fn old_responses_without_status_are_open() {
        let m = Manifest::parse(&sample("mods/a.jar", "mods/a/a.jar", SHA)).unwrap();
        assert_eq!(m.status, ServerStatus::Open);
        assert_eq!(m.status_message, None);
    }

    #[test]
    fn reads_status_and_message_from_the_server() {
        let json = sample("mods/a.jar", "mods/a/a.jar", SHA);
        let with_status =
            json.replacen('{', r#"{"status":"closed","statusMessage":"시즌 종료","#, 1);
        let m = Manifest::parse(&with_status).unwrap();
        assert_eq!(m.status, ServerStatus::Closed);
        assert_eq!(m.status_message.as_deref(), Some("시즌 종료"));
    }

    #[test]
    fn rejects_files_over_four_gigabytes_with_a_clear_message() {
        let json =
            sample("mods/a.jar", "mods/a/a.jar", SHA).replace("\"size\":3", "\"size\":4294967296");
        let message = Manifest::parse(&json).unwrap_err().to_string();
        assert!(message.contains("4GB"), "{message}");
    }

    #[test]
    fn rejects_bad_paths_and_hash() {
        assert!(Manifest::parse(&sample("../a.jar", "mods/a/a.jar", SHA)).is_err());
        assert!(Manifest::parse(&sample("mods/a.jar", "/abs/a.jar", SHA)).is_err());
        assert!(Manifest::parse(&sample("mods/a.jar", "mods/a/a.jar", "zz")).is_err());
    }

    #[test]
    fn rejects_unknown_format() {
        let json = sample("mods/a.jar", "mods/a/a.jar", SHA)
            .replace("\"formatVersion\":1", "\"formatVersion\":9");
        assert!(matches!(
            Manifest::parse(&json),
            Err(Error::UnsupportedFormat(9))
        ));
    }
}
