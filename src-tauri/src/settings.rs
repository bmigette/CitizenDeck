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
    /// Write debug logs to `%APPDATA%\CitizenDeck\logs\citizen-deck.log`. Enabled by default.
    #[serde(default = "default_true")]
    pub debug_log: bool,
    /// Active layout preference and auto-switch rules for the local PC window.
    #[serde(default)]
    pub local_prefs: DevicePrefs,
    pub remote: RemoteSettings,
    pub uex: UexSettings,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct DevicePrefs {
    /// Preferred/default active layout ID for this device.
    pub layout_id: Option<String>,
    /// Whether event-based automatic layout switching is enabled on this device.
    #[serde(default = "default_true")]
    pub auto_switch: bool,
    /// Ordered auto-switch rules (first matching enabled rule wins).
    #[serde(default)]
    pub rules: Vec<LayoutRule>,
}

impl Default for DevicePrefs {
    fn default() -> Self {
        Self {
            layout_id: None,
            auto_switch: true,
            rules: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LayoutRule {
    pub id: String,
    pub layout_id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Trigger kind: `ship`, `context`, `operator_mode`, `master_mode`, `locomotion`,
    /// `vehicle_type`, `crew_role`, `landed`, `armistice`.
    pub trigger: String,
    pub value: String,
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
    #[serde(default)]
    pub prefs: DevicePrefs,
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
            local_prefs: DevicePrefs::default(),
            remote: RemoteSettings::default(),
            uex: UexSettings::default(),
        }
    }
}

/// `%APPDATA%\CitizenDeck` on Windows.
/// On first run after upgrading from SC Companion, copies existing config/layout/cache files once.
pub fn data_dir() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("CitizenDeck");
    let legacy = base.join("SCCompanion");
    migrate_legacy_dir(&legacy, &dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn migrate_legacy_dir(legacy: &Path, dir: &Path) {
    if dir.exists() || !legacy.is_dir() {
        return;
    }
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    for name in [
        "settings.json",
        "layouts.json",
        "uex_cache.json",
        "uex_distances.json",
    ] {
        let src = legacy.join(name);
        let dst = dir.join(name);
        if src.is_file() && !dst.exists() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_sccompanion_files_once() {
        let root = std::env::temp_dir().join(format!("citizen-deck-migrate-{}", rand::random::<u32>()));
        let legacy = root.join("SCCompanion");
        let target = root.join("CitizenDeck");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("settings.json"), r#"{"demo":true}"#).unwrap();
        std::fs::write(legacy.join("layouts.json"), "[]").unwrap();

        migrate_legacy_dir(&legacy, &target);
        assert_eq!(std::fs::read_to_string(target.join("settings.json")).unwrap(), r#"{"demo":true}"#);
        assert_eq!(std::fs::read_to_string(target.join("layouts.json")).unwrap(), "[]");

        // Second call does not overwrite already-migrated files.
        std::fs::write(target.join("settings.json"), r#"{"demo":false}"#).unwrap();
        migrate_legacy_dir(&legacy, &target);
        assert_eq!(std::fs::read_to_string(target.join("settings.json")).unwrap(), r#"{"demo":false}"#);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn device_prefs_roundtrip_and_legacy_defaults() {
        // Legacy settings.json without local_prefs or device prefs loads cleanly.
        let legacy: Settings = serde_json::from_str(
            r#"{
                "demo": true,
                "remote": {
                    "enabled": true,
                    "port": 47801,
                    "devices": [{
                        "id": "abc123",
                        "name": "Pixel",
                        "token_hash": "deadbeef",
                        "created_unix": 100
                    }]
                }
            }"#,
        )
        .unwrap();
        assert_eq!(legacy.local_prefs, DevicePrefs::default());
        assert!(legacy.local_prefs.auto_switch);
        assert_eq!(legacy.remote.devices[0].prefs, DevicePrefs::default());

        // Prefs with rules round-trip cleanly.
        let mut s = legacy;
        s.local_prefs.layout_id = Some("cockpit".to_owned());
        s.local_prefs.rules.push(LayoutRule {
            id: "r1".to_owned(),
            layout_id: "mining-clone".to_owned(),
            enabled: true,
            trigger: "ship".to_owned(),
            value: "Prospector".to_owned(),
        });
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(back.local_prefs, s.local_prefs);
    }
}
