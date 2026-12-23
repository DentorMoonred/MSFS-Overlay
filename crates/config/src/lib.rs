use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub simbrief: SimBriefSettings,
    #[serde(default)]
    pub simconnect: SimConnectSettings,
    #[serde(default)]
    pub active: HashMap<String, String>,
    #[serde(default = "default_language")]
    pub language: String,
    /// None = first run or old version of settings.json, will be migrated in main.rs.
    #[serde(default)]
    pub skin: Option<String>,
    // YouTube settings
    #[serde(default)]
    pub youtube: YoutubeSettings,
    /// Twitch settings
    #[serde(default)]
    pub twitch: TwitchSettings,
    /// Vkontakte settings
    #[serde(default)]
    pub vk: VkSettings,
}

/// Language Options (Default LANG)
fn default_language() -> String {
    "en".to_string()
}

/// SimBrief
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimBriefSettings {
    pub pilot_id: Option<String>,
    pub enabled: bool,
    pub prefer_over_efb: bool,
    pub refresh_interval_min: u32,
}

impl Default for SimBriefSettings {
    fn default() -> Self {
        Self {
            pilot_id: None,
            enabled: true,
            prefer_over_efb: true,
            refresh_interval_min: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimConnectSettings {
    pub update_interval_ms: u32,
}

/// YouTube
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YoutubeSettings {
    pub enabled: bool,
    pub channel: Option<String>,
    pub auto_detect: bool,
}

impl Default for YoutubeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            auto_detect: false,
        }
    }
}

/// Twitch
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TwitchSettings {
    pub enabled: bool,
    pub channel: Option<String>,
}

impl Default for TwitchSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
        }
    }
}

/// SimConnect
impl Default for SimConnectSettings {
    fn default() -> Self {
        Self { update_interval_ms: 500 }
    }
}

fn settings_path() -> PathBuf {
    let base = std::env::var("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."));
    base.join("MSFS Overlay").join("settings.json")
}

pub fn load() -> Settings {
    let path = settings_path();
    if !path.exists() {
        return Settings::default();
    }
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let path = settings_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(())
}

// VK Live
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VkSettings {
    pub enabled: bool,
    pub channel: Option<String>,
    #[serde(default)]
    pub connect_token: Option<String>,
    #[serde(default)]
    pub subscribe_token: Option<String>,
}

impl Default for VkSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            channel: None,
            connect_token: None,
            subscribe_token: None,
        }
    }
}