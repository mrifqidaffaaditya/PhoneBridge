use anyhow::Result;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::crypto::{hex_decode_32, hex_encode};
use crate::DEFAULT_PORT;

fn default_gain_percent() -> u16 {
    crate::audio::gain::DEFAULT_GAIN_PERCENT
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub bind_ip: String,
    pub port: u16,
    /// Pairing key stored as hex (DPAPI-protected in production on Windows).
    pub protected_key_hex: String,
    pub speaker_enabled: bool,
    pub mic_enabled: bool,
    #[serde(default = "default_gain_percent")]
    pub speaker_gain_percent: u16,
    #[serde(default = "default_gain_percent")]
    pub mic_gain_percent: u16,
    pub video_monitor_index: usize,
    pub video_width: u32,
    pub video_height: u32,
    pub video_fps: u32,
    pub cable_device_name: String,
}

impl Config {
    pub fn generate_default() -> Self {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        Self {
            bind_ip: "0.0.0.0".to_string(),
            port: DEFAULT_PORT,
            protected_key_hex: hex_encode(&key),
            speaker_enabled: true,
            mic_enabled: false,
            speaker_gain_percent: default_gain_percent(),
            mic_gain_percent: default_gain_percent(),
            video_monitor_index: 1,
            video_width: 1280,
            video_height: 720,
            video_fps: 30,
            cable_device_name: "CABLE Input".to_string(),
        }
    }

    pub fn pairing_key(&self) -> Result<[u8; 32]> {
        hex_decode_32(&self.protected_key_hex)
    }

    pub fn default_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("PhoneBridge").join("config.toml")
        } else if let Ok(home) = std::env::var("HOME") {
            PathBuf::from(home).join(".config").join("phonebridge").join("config.toml")
        } else {
            PathBuf::from("config.toml")
        }
    }

    pub fn load(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(toml::from_str(&content)?)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(self)?;
        fs::write(path, body)?;
        Ok(())
    }
}
