use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::http::get;
use crate::layout::Layout;
use crate::manifest::{Manifest, ManifestGame, ManifestServer, ServerStatus};
use crate::members::Viewer;
use crate::paths::is_safe_slug;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerListItem {
    pub server: ManifestServer,
    pub game: ManifestGame,
    pub revision: u32,
    pub published_at: String,
    #[serde(default)]
    pub status: ServerStatus,
    #[serde(default)]
    pub status_message: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fetched<T> {
    pub value: T,
    pub from_cache: bool,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Api {
    base: String,
    cache_dir: PathBuf,
    viewer: Option<Viewer>,
}

impl Api {
    pub fn new(layout: &Layout, base: &str) -> Self {
        Api {
            base: base.trim_end_matches('/').to_string(),
            cache_dir: layout.root().join("cache"),
            viewer: None,
        }
    }

    pub fn with_viewer(mut self, viewer: Option<Viewer>) -> Self {
        self.viewer = viewer;
        self
    }

    pub fn list_servers(&self) -> Result<Fetched<Vec<ServerListItem>>> {
        let (json, from_cache) = self.fetch("/launcher/servers", "servers")?;
        let value = serde_json::from_str(&json).map_err(|e| Error::Manifest(e.to_string()))?;
        Ok(Fetched {
            value,
            from_cache,
            warning: None,
        })
    }

    pub fn manifest(&self, slug: &str) -> Result<Fetched<Manifest>> {
        if !is_safe_slug(slug) {
            return Err(Error::UnsafePath(slug.to_string()));
        }
        let (json, from_cache) = self.fetch(
            &format!("/launcher/servers/{slug}/manifest"),
            &format!("manifest-{slug}"),
        )?;
        Ok(Fetched {
            value: Manifest::parse(&json)?,
            from_cache,
            warning: None,
        })
    }

    fn fetch(&self, path: &str, cache_stem: &str) -> Result<(String, bool)> {
        fs::create_dir_all(&self.cache_dir).at(&self.cache_dir)?;
        let suffix = self
            .viewer
            .as_ref()
            .map(|v| format!("-{}", v.uuid))
            .unwrap_or_default();
        let cache = self.cache_dir.join(format!("{cache_stem}{suffix}.json"));
        let part = self
            .cache_dir
            .join(format!("{cache_stem}{suffix}.json.part"));
        let url = format!("{}{path}", self.base);
        let bearer = self.viewer.as_ref().map(|v| v.token.as_str());
        match get(&url, bearer) {
            Ok(reply) if reply.status == 200 => {
                fs::write(&part, &reply.body).at(&part)?;
                fs::rename(&part, &cache).at(&cache)?;
                Ok((reply.body, false))
            }
            Ok(reply) if reply.status == 401 => Err(Error::TokenRejected),
            Ok(reply) if matches!(reply.status, 403 | 404) => Err(Error::Http(reply.status)),
            other => {
                let reason = match other {
                    Ok(reply) => format!("HTTP {}", reply.status),
                    Err(error) => error.to_string(),
                };
                match fs::read_to_string(&cache) {
                    Ok(json) => Ok((json, true)),
                    Err(_) => Err(Error::Download(format!("{url} ({reason})"))),
                }
            }
        }
    }
}
