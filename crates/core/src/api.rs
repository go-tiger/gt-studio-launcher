use std::fs;
use std::path::PathBuf;

use portablemc::download;
use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;
use crate::manifest::{Manifest, ManifestGame, ManifestServer};
use crate::paths::is_safe_slug;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerListItem {
    pub server: ManifestServer,
    pub game: ManifestGame,
    pub revision: u32,
    pub published_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Fetched<T> {
    pub value: T,
    pub from_cache: bool,
}

#[derive(Debug, Clone)]
pub struct Api {
    base: String,
    cache_dir: PathBuf,
}

impl Api {
    pub fn new(layout: &Layout, base: &str) -> Self {
        Api {
            base: base.trim_end_matches('/').to_string(),
            cache_dir: layout.root().join("cache"),
        }
    }

    pub fn list_servers(&self) -> Result<Fetched<Vec<ServerListItem>>> {
        let (json, from_cache) = self.fetch("/launcher/servers", "servers.json")?;
        let value = serde_json::from_str(&json).map_err(|e| Error::Manifest(e.to_string()))?;
        Ok(Fetched { value, from_cache })
    }

    pub fn manifest(&self, slug: &str) -> Result<Fetched<Manifest>> {
        if !is_safe_slug(slug) {
            return Err(Error::UnsafePath(slug.to_string()));
        }
        let (json, from_cache) = self.fetch(
            &format!("/launcher/servers/{slug}/manifest"),
            &format!("manifest-{slug}.json"),
        )?;
        Ok(Fetched {
            value: Manifest::parse(&json)?,
            from_cache,
        })
    }

    fn fetch(&self, path: &str, cache_name: &str) -> Result<(String, bool)> {
        fs::create_dir_all(&self.cache_dir).at(&self.cache_dir)?;
        let cache = self.cache_dir.join(cache_name);
        let part = self.cache_dir.join(format!("{cache_name}.part"));
        let _ = fs::remove_file(&part);
        let url = format!("{}{path}", self.base);
        let result = download::single(url.as_str(), part.as_path()).download(());
        match result {
            Ok(_) => {
                let json = fs::read_to_string(&part).at(&part)?;
                fs::rename(&part, &cache).at(&cache)?;
                Ok((json, false))
            }
            Err(error) => {
                let _ = fs::remove_file(&part);
                match fs::read_to_string(&cache) {
                    Ok(json) => Ok((json, true)),
                    Err(_) => Err(Error::Download(format!("{url} ({:?})", error.kind()))),
                }
            }
        }
    }
}
