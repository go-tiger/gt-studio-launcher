use std::collections::HashMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

pub const DEFAULT_API_BASE: &str = "http://localhost:8010";

fn default_api_base() -> String {
    DEFAULT_API_BASE.to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_api_base")]
    pub api_base: String,
    #[serde(default)]
    pub optional: HashMap<String, HashMap<String, bool>>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            api_base: default_api_base(),
            optional: HashMap::new(),
        }
    }
}

pub fn normalize_api_base(value: &str) -> Result<String> {
    let trimmed = value.trim().trim_end_matches('/');
    if !(trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        || trimmed.len() < 9
        || trimmed.chars().any(char::is_whitespace)
    {
        return Err(Error::Other(format!(
            "서버 주소가 올바르지 않습니다: {value}"
        )));
    }
    Ok(trimmed.to_string())
}

impl Settings {
    pub fn load(layout: &Layout) -> Settings {
        let file = layout.root().join("settings.json");
        fs::read_to_string(file)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, layout: &Layout) -> Result<()> {
        let file = layout.root().join("settings.json");
        fs::create_dir_all(layout.root()).at(layout.root())?;
        let part = layout.root().join("settings.json.part");
        let json = serde_json::to_string_pretty(self).map_err(|e| Error::Other(e.to_string()))?;
        fs::write(&part, json).at(&part)?;
        fs::rename(&part, &file).at(&file)?;
        Ok(())
    }

    pub fn set_api_base(&mut self, value: &str) -> Result<()> {
        self.api_base = normalize_api_base(value)?;
        Ok(())
    }

    pub fn optional_for(&self, slug: &str) -> HashMap<String, bool> {
        self.optional.get(slug).cloned().unwrap_or_default()
    }

    pub fn set_optional(&mut self, slug: &str, path: &str, enabled: bool) {
        self.optional
            .entry(slug.to_string())
            .or_default()
            .insert(path.to_string(), enabled);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_api_base() {
        assert_eq!(
            normalize_api_base(" https://api.example.com/ ").unwrap(),
            "https://api.example.com"
        );
        assert!(normalize_api_base("ftp://x").is_err());
        assert!(normalize_api_base("http://").is_err());
        assert!(normalize_api_base("http://a b").is_err());
    }
}
