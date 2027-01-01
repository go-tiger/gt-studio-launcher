use std::collections::HashMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

pub const DEFAULT_API_BASE: &str = match option_env!("GT_LAUNCHER_API_BASE") {
    Some(base) => base,
    None => "http://localhost:8010",
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JavaChoice {
    #[default]
    Auto,
    Bundled,
    System,
    Path(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Display {
    pub fullscreen: bool,
    pub width: u16,
    pub height: u16,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            fullscreen: false,
            width: 1280,
            height: 720,
        }
    }
}

impl Display {
    pub fn normalized(self) -> Display {
        let clamp = |value: u16, fallback: u16| {
            if (640..=7680).contains(&value) {
                value
            } else {
                fallback
            }
        };
        Display {
            fullscreen: self.fullscreen,
            width: clamp(self.width, 1280),
            height: if (360..=4320).contains(&self.height) {
                self.height
            } else {
                720
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub api_base: String,
    #[serde(default)]
    pub optional: HashMap<String, HashMap<String, bool>>,
    #[serde(default)]
    pub memory: HashMap<String, u32>,
    #[serde(default)]
    pub default_memory: Option<u32>,
    #[serde(default)]
    pub display: Display,
    #[serde(default)]
    pub java: JavaChoice,
    #[serde(default)]
    pub server_display: HashMap<String, Display>,
    #[serde(default)]
    pub server_java: HashMap<String, JavaChoice>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_base: Option<String>,
    #[serde(default)]
    optional: HashMap<String, HashMap<String, bool>>,
    #[serde(default)]
    memory: HashMap<String, u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_memory: Option<u32>,
    #[serde(default, skip_serializing_if = "is_default_display")]
    display: Display,
    #[serde(default, skip_serializing_if = "is_default_java")]
    java: JavaChoice,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    server_display: HashMap<String, Display>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    server_java: HashMap<String, JavaChoice>,
}

fn is_default_java(java: &JavaChoice) -> bool {
    *java == JavaChoice::Auto
}

fn is_default_display(display: &Display) -> bool {
    *display == Display::default()
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            api_base: DEFAULT_API_BASE.to_string(),
            optional: HashMap::new(),
            memory: HashMap::new(),
            default_memory: None,
            display: Display::default(),
            java: JavaChoice::Auto,
            server_display: HashMap::new(),
            server_java: HashMap::new(),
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
        let stored: StoredSettings = fs::read_to_string(file)
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        Settings {
            api_base: stored
                .api_base
                .and_then(|base| normalize_api_base(&base).ok())
                .unwrap_or_else(|| DEFAULT_API_BASE.to_string()),
            optional: stored.optional,
            memory: stored.memory,
            default_memory: stored.default_memory,
            display: stored.display.normalized(),
            java: stored.java,
            server_display: stored
                .server_display
                .into_iter()
                .map(|(slug, display)| (slug, display.normalized()))
                .collect(),
            server_java: stored.server_java,
        }
    }

    pub fn save(&self, layout: &Layout) -> Result<()> {
        let file = layout.root().join("settings.json");
        fs::create_dir_all(layout.root()).at(layout.root())?;
        let part = layout.root().join("settings.json.part");
        let stored = StoredSettings {
            api_base: (self.api_base != DEFAULT_API_BASE).then(|| self.api_base.clone()),
            optional: self.optional.clone(),
            memory: self.memory.clone(),
            default_memory: self.default_memory,
            display: self.display,
            java: self.java.clone(),
            server_display: self.server_display.clone(),
            server_java: self.server_java.clone(),
        };
        let json =
            serde_json::to_string_pretty(&stored).map_err(|e| Error::Other(e.to_string()))?;
        fs::write(&part, json).at(&part)?;
        fs::rename(&part, &file).at(&file)?;
        Ok(())
    }

    pub fn reset_api_base(&mut self) {
        self.api_base = DEFAULT_API_BASE.to_string();
    }

    pub fn set_api_base(&mut self, value: &str) -> Result<()> {
        self.api_base = normalize_api_base(value)?;
        Ok(())
    }

    pub fn optional_for(&self, slug: &str) -> HashMap<String, bool> {
        self.optional.get(slug).cloned().unwrap_or_default()
    }

    pub fn memory_for(&self, slug: &str) -> Option<u32> {
        self.memory.get(slug).copied()
    }

    pub fn effective_memory_for(&self, slug: &str) -> Option<u32> {
        self.memory_for(slug).or(self.default_memory)
    }

    pub fn effective_display_for(&self, slug: &str) -> Display {
        self.server_display
            .get(slug)
            .copied()
            .unwrap_or(self.display)
    }

    pub fn effective_java_for(&self, slug: &str) -> JavaChoice {
        self.server_java
            .get(slug)
            .cloned()
            .unwrap_or_else(|| self.java.clone())
    }

    pub fn set_server_display(&mut self, slug: &str, display: Option<Display>) {
        match display {
            Some(value) => {
                self.server_display
                    .insert(slug.to_string(), value.normalized());
            }
            None => {
                self.server_display.remove(slug);
            }
        }
    }

    pub fn set_server_java(&mut self, slug: &str, java: Option<JavaChoice>) {
        match java {
            Some(value) => {
                self.server_java.insert(slug.to_string(), value);
            }
            None => {
                self.server_java.remove(slug);
            }
        }
    }

    pub fn set_java(&mut self, java: JavaChoice) {
        self.java = java;
    }

    pub fn set_display(&mut self, display: Display) {
        self.display = display.normalized();
    }

    pub fn set_default_memory(&mut self, max_mb: Option<u32>) {
        self.default_memory = max_mb.filter(|value| *value > 0);
    }

    pub fn set_memory(&mut self, slug: &str, max_mb: Option<u32>) {
        match max_mb {
            Some(value) => {
                self.memory.insert(slug.to_string(), value);
            }
            None => {
                self.memory.remove(slug);
            }
        }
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
    fn display_is_clamped_and_defaults_are_not_stored() {
        let mut settings = Settings::default();
        settings.set_display(Display {
            fullscreen: true,
            width: 10,
            height: 60000,
        });
        assert_eq!(
            settings.display,
            Display {
                fullscreen: true,
                width: 1280,
                height: 720
            }
        );
        settings.set_display(Display {
            fullscreen: false,
            width: 1920,
            height: 1080,
        });
        assert_eq!(settings.display.width, 1920);
    }

    #[test]
    fn java_choice_round_trips_and_defaults_to_auto() {
        let mut settings = Settings::default();
        assert_eq!(settings.java, JavaChoice::Auto);
        settings.set_java(JavaChoice::System);
        assert_eq!(settings.java, JavaChoice::System);
        assert_eq!(
            serde_json::to_string(&JavaChoice::Bundled).unwrap(),
            "\"bundled\""
        );
    }

    #[test]
    fn a_chosen_java_path_round_trips_and_old_values_still_load() {
        let choice = JavaChoice::Path(r"C:\Java\jdk-21\bin\javaw.exe".to_string());
        let json = serde_json::to_string(&choice).unwrap();
        assert_eq!(serde_json::from_str::<JavaChoice>(&json).unwrap(), choice);
        assert!(json.starts_with("{\"path\""));
        for old in ["\"auto\"", "\"bundled\"", "\"system\""] {
            assert!(serde_json::from_str::<JavaChoice>(old).is_ok());
        }
        let mut settings = Settings::default();
        settings.set_java(choice.clone());
        assert_eq!(settings.effective_java_for("a"), choice);
        settings.set_server_java("a", Some(JavaChoice::Bundled));
        assert_eq!(settings.effective_java_for("a"), JavaChoice::Bundled);
    }

    #[test]
    fn server_display_and_java_win_over_common_and_can_be_cleared() {
        let mut settings = Settings::default();
        settings.set_java(JavaChoice::Bundled);
        assert_eq!(settings.effective_java_for("a"), JavaChoice::Bundled);
        settings.set_server_java("a", Some(JavaChoice::System));
        assert_eq!(settings.effective_java_for("a"), JavaChoice::System);
        assert_eq!(settings.effective_java_for("b"), JavaChoice::Bundled);
        settings.set_server_java("a", None);
        assert_eq!(settings.effective_java_for("a"), JavaChoice::Bundled);

        let full = Display {
            fullscreen: true,
            width: 1920,
            height: 1080,
        };
        settings.set_server_display("a", Some(full));
        assert_eq!(settings.effective_display_for("a"), full);
        assert_eq!(settings.effective_display_for("b"), Display::default());
        settings.set_server_display("a", None);
        assert_eq!(settings.effective_display_for("a"), Display::default());
    }

    #[test]
    fn server_memory_wins_over_common_memory() {
        let mut settings = Settings::default();
        assert_eq!(settings.effective_memory_for("a"), None);
        settings.set_default_memory(Some(3072));
        assert_eq!(settings.effective_memory_for("a"), Some(3072));
        settings.set_memory("a", Some(6144));
        assert_eq!(settings.effective_memory_for("a"), Some(6144));
        assert_eq!(settings.effective_memory_for("b"), Some(3072));
        settings.set_default_memory(None);
        assert_eq!(settings.effective_memory_for("b"), None);
    }

    #[test]
    fn memory_choice_is_stored_per_server_and_can_be_cleared() {
        let mut settings = Settings::default();
        settings.set_memory("a", Some(4096));
        assert_eq!(settings.memory_for("a"), Some(4096));
        assert_eq!(settings.memory_for("b"), None);
        settings.set_memory("a", None);
        assert_eq!(settings.memory_for("a"), None);
    }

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

    fn temp_layout(name: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!("gt-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Layout::new(dir)
    }

    #[test]
    fn default_address_is_not_stored() {
        let layout = temp_layout("default");
        let mut settings = Settings::default();
        settings.set_optional("a", "mods/x.jar", true);
        settings.save(&layout).unwrap();
        let json = fs::read_to_string(layout.root().join("settings.json")).unwrap();
        assert!(!json.contains("api_base"));
        assert_eq!(Settings::load(&layout).api_base, DEFAULT_API_BASE);
        let _ = fs::remove_dir_all(layout.root());
    }

    #[test]
    fn custom_address_is_stored_and_reset_drops_it() {
        let layout = temp_layout("custom");
        let mut settings = Settings::default();
        settings.set_api_base("https://other.example.com/").unwrap();
        settings.save(&layout).unwrap();
        assert_eq!(
            Settings::load(&layout).api_base,
            "https://other.example.com"
        );
        let mut loaded = Settings::load(&layout);
        loaded.reset_api_base();
        loaded.save(&layout).unwrap();
        let json = fs::read_to_string(layout.root().join("settings.json")).unwrap();
        assert!(!json.contains("api_base"));
        let _ = fs::remove_dir_all(layout.root());
    }

    #[test]
    fn old_file_with_explicit_address_keeps_working() {
        let layout = temp_layout("old");
        fs::create_dir_all(layout.root()).unwrap();
        fs::write(
            layout.root().join("settings.json"),
            r#"{"api_base":"http://localhost:8010","optional":{}}"#,
        )
        .unwrap();
        assert_eq!(Settings::load(&layout).api_base, "http://localhost:8010");
        let _ = fs::remove_dir_all(layout.root());
    }
}
