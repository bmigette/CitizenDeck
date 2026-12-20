//! Persistent app settings, stored as JSON in the user's app-data folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const LOCAL_PORT: u16 = 47800;
pub const DEFAULT_REMOTE_PORT: u16 = 47801;

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folder of the game channel to use (e.g. `...\StarCitizen\LIVE`). `None` = auto-detect.
    pub channel_path: Option<PathBuf>,
    /// Passphrase typed by the player. Used only when `user.cfg` doesn't hold one.
    pub manual_passphrase: Option<String>,
    /// Telemetry endpoint override. `None` = read it from Game.log, else 127.0.0.1:2942.
    pub telemetry_addr: Option<String>,
    /// Play generated data instead of connecting to the game.
    pub demo: bool,
    /// Write debug logs to `%APPDATA%\SCCompanion\logs\sc-companion.log`. Enabled by default.
    #[serde(default = "default_true")]
    pub debug_log: bool,
    pub remote: RemoteSettings,
    pub uex: UexSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct RemoteSettings {
    /// Accept paired phones and tablets on the local network.
    pub enabled: bool,
    pub port: u16,
    pub devices: Vec<PairedDevice>,
}

impl Default for RemoteSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_REMOTE_PORT,
            devices: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PairedDevice {
    pub id: String,
    pub name: String,
    /// SHA-256 of the device token. The token itself is only stored on the device.
    pub token_hash: String,
    pub created_unix: u64,
    #[serde(default)]
    pub last_seen_unix: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct UexSettings {
    /// Cargo capacity override in SCU. `None` = look the ship up in UEX.
    pub cargo_scu: Option<u32>,
}

impl Default for UexSettings {
    fn default() -> Self {
        Self { cargo_scu: None }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            channel_path: None,
            manual_passphrase: None,
            telemetry_addr: None,
            demo: false,
            debug_log: true,
            remote: RemoteSettings::default(),
            uex: UexSettings::default(),
        }
    }
}

/// `%APPDATA%\SCCompanion` on Windows.
pub fn data_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("SCCompanion");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Writes atomically: a crash mid-write never leaves a half file.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> anyhow::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or_default()
}
