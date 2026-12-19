//! Finds the Star Citizen install, reads Game.log and turns telemetry on in `user.cfg`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rand::distr::{Alphanumeric, SampleString};
use regex::Regex;
use serde::Serialize;

pub const KEY_ENABLED: &str = "server.game.telemetry.enabled";
pub const KEY_PASSPHRASE: &str = "server.game.telemetry.passphrase";
pub const KEY_ACTIONS: &str = "server.game.telemetry.trigger.actions.enabled";
pub const DEFAULT_ADDR: &str = "127.0.0.1:2942";
const CHANNELS: [&str; 5] = ["LIVE", "PTU", "EPTU", "TECH-PREVIEW", "HOTFIX"];

#[derive(Clone, Debug, Serialize)]
pub struct Channel {
    pub name: String,
    pub path: PathBuf,
    /// Seconds since the Game.log was last written, if there is one.
    pub log_age_secs: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct UserCfgState {
    pub exists: bool,
    pub telemetry_enabled: bool,
    pub passphrase_set: bool,
    pub actions_enabled: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct GameInfo {
    pub channels: Vec<Channel>,
    pub selected: Option<Channel>,
    pub user_cfg: UserCfgState,
    /// Telemetry endpoint announced in Game.log, if any.
    pub log_addr: Option<String>,
    /// The game wrote its log in the last 2 minutes.
    pub running: bool,
}

/// Every channel folder that looks like a Star Citizen install, newest Game.log first.
pub fn find_channels() -> Vec<Channel> {
    let mut roots: BTreeSet<PathBuf> = BTreeSet::new();
    for root in launcher_roots() {
        roots.insert(root);
    }
    for root in default_roots() {
        roots.insert(root);
    }

    let mut channels: Vec<Channel> = Vec::new();
    for root in roots {
        for name in CHANNELS {
            let path = root.join(name);
            if is_channel(&path) && !channels.iter().any(|c| same_path(&c.path, &path)) {
                channels.push(Channel {
                    name: name.to_owned(),
                    log_age_secs: log_age(&path),
                    path,
                });
            }
        }
    }
    // LIVE first, then the most recently played.
    channels.sort_by_key(|c| (c.name != "LIVE", c.log_age_secs.unwrap_or(u64::MAX)));
    channels
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy())
}

fn is_channel(path: &Path) -> bool {
    path.join("Bin64").join("StarCitizen.exe").exists()
        || path.join("Data.p4k").exists()
        || path.join("Game.log").exists()
}

fn log_age(channel: &Path) -> Option<u64> {
    let modified = std::fs::metadata(channel.join("Game.log")).ok()?.modified().ok()?;
    Some(SystemTime::now().duration_since(modified).map(|d| d.as_secs()).unwrap_or(0))
}

/// Install roots (the `StarCitizen` folder) mentioned in the RSI Launcher's logs and store.
fn launcher_roots() -> Vec<PathBuf> {
    let Some(appdata) = dirs::config_dir() else {
        return Vec::new();
    };
    let launcher = appdata.join("rsilauncher");
    let mut files = vec![
        launcher.join("logs").join("log.log"),
        launcher.join("logs").join("log.old.log"),
        launcher.join("launcher store.json"),
    ];
    if let Ok(entries) = std::fs::read_dir(launcher.join("logs")) {
        files.extend(entries.flatten().map(|e| e.path()));
    }

    let re = Regex::new(r#"(?i)([a-z]:(?:\\\\|\\|/)[^"'\r\n<>|,]*?StarCitizen)(?:\\\\|\\|/)+(?:LIVE|PTU|EPTU|TECH-PREVIEW|HOTFIX)\b"#)
        .expect("valid regex");
    let mut out = BTreeSet::new();
    for file in files {
        let Ok(meta) = std::fs::metadata(&file) else { continue };
        if meta.len() > 20 * 1024 * 1024 {
            continue;
        }
        let Ok(bytes) = std::fs::read(&file) else { continue };
        let text = String::from_utf8_lossy(&bytes);
        for cap in re.captures_iter(&text) {
            let raw = cap[1].replace("\\\\", "\\");
            out.insert(PathBuf::from(raw));
        }
    }
    out.into_iter().collect()
}

fn default_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for letter in b'C'..=b'Z' {
        let drive = format!("{}:\\", letter as char);
        if !Path::new(&drive).exists() {
            continue;
        }
        for sub in [
            "Program Files\\Roberts Space Industries\\StarCitizen",
            "Roberts Space Industries\\StarCitizen",
            "Games\\Roberts Space Industries\\StarCitizen",
            "Jeux\\Roberts Space Industries\\StarCitizen",
            "StarCitizen",
        ] {
            out.push(PathBuf::from(&drive).join(sub));
        }
    }
    out
}

/// Builds the full picture for the selected (or best) channel.
pub fn inspect(override_path: Option<&Path>) -> GameInfo {
    let channels = find_channels();
    let selected = match override_path {
        Some(path) => Some(Channel {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_path_buf(),
            log_age_secs: log_age(path),
        }),
        None => channels.first().cloned(),
    };
    let (user_cfg, log_addr, running) = match &selected {
        Some(ch) => (
            read_user_cfg_state(&ch.path),
            log_telemetry_addr(&ch.path),
            ch.log_age_secs.is_some_and(|age| age < 120),
        ),
        None => (UserCfgState::default(), None, false),
    };
    GameInfo {
        channels,
        selected,
        user_cfg,
        log_addr,
        running,
    }
}

// ---------------------------------------------------------------------------------------------
// user.cfg

pub fn user_cfg_path(channel: &Path) -> PathBuf {
    channel.join("user.cfg")
}

/// `key = value` pairs, with comments (`;`, `--`, `#`, `//`) skipped.
pub fn parse_cfg(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || [";", "--", "#", "//"].iter().any(|c| line.starts_with(c)) {
                return None;
            }
            let (key, value) = line.split_once('=').map_or_else(
                // The console syntax `key value` is accepted by the game too.
                || line.split_once(char::is_whitespace).unwrap_or((line, "")),
                |kv| kv,
            );
            Some((key.trim().to_owned(), value.trim().to_owned()))
        })
        .collect()
}

pub fn cfg_get(entries: &[(String, String)], key: &str) -> Option<String> {
    entries
        .iter()
        .rev()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.clone())
}

fn read_user_cfg_state(channel: &Path) -> UserCfgState {
    let Ok(text) = std::fs::read_to_string(user_cfg_path(channel)) else {
        return UserCfgState::default();
    };
    let entries = parse_cfg(&text);
    let on = |key| cfg_get(&entries, key).is_some_and(|v| v.trim() == "1");
    UserCfgState {
        exists: true,
        telemetry_enabled: on(KEY_ENABLED),
        passphrase_set: cfg_get(&entries, KEY_PASSPHRASE).is_some_and(|v| !v.is_empty()),
        actions_enabled: on(KEY_ACTIONS),
    }
}

/// The passphrase the game will use: `user.cfg` first, then the profile's attributes.
pub fn read_passphrase(channel: &Path) -> Option<String> {
    if let Ok(text) = std::fs::read_to_string(user_cfg_path(channel)) {
        if let Some(value) = cfg_get(&parse_cfg(&text), KEY_PASSPHRASE).filter(|v| !v.is_empty()) {
            return Some(value);
        }
    }
    // When the passphrase is set in the options menu the game saves it in the profile.
    let attributes = channel
        .join("user")
        .join("client")
        .join("0")
        .join("Profiles")
        .join("default")
        .join("attributes.xml");
    let text = std::fs::read_to_string(attributes).ok()?;
    let re = Regex::new(r#"(?i)<Attr\s+name="[^"]*telemetry[^"]*pass[^"]*"\s+value="([^"]+)""#).ok()?;
    re.captures(&text).map(|c| c[1].to_owned())
}

/// Sets telemetry keys in `user.cfg`, keeping every other line. Backs the file up once.
/// Returns the passphrase that is now configured.
pub fn enable_telemetry(channel: &Path, actions: bool) -> anyhow::Result<String> {
    let path = user_cfg_path(channel);
    let original = std::fs::read_to_string(&path).unwrap_or_default();
    if !original.is_empty() {
        let backup = channel.join("user.cfg.sccompanion.bak");
        if !backup.exists() {
            std::fs::write(&backup, &original)?;
        }
    }

    let entries = parse_cfg(&original);
    let passphrase = cfg_get(&entries, KEY_PASSPHRASE)
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| Alphanumeric.sample_string(&mut rand::rng(), 32));

    let mut wanted: Vec<(&str, String)> = vec![
        (KEY_ENABLED, "1".to_owned()),
        (KEY_PASSPHRASE, passphrase.clone()),
    ];
    if actions {
        wanted.push((KEY_ACTIONS, "1".to_owned()));
    }

    let mut lines: Vec<String> = Vec::new();
    let mut written: BTreeSet<&str> = BTreeSet::new();
    for line in original.lines() {
        let key = parse_cfg(line).first().map(|(k, _)| k.clone());
        match key.and_then(|k| wanted.iter().find(|(w, _)| w.eq_ignore_ascii_case(&k))) {
            Some((key, value)) => {
                if written.insert(key) {
                    lines.push(format!("{key} = {value}"));
                }
            }
            None => lines.push(line.to_owned()),
        }
    }
    for (key, value) in &wanted {
        if !written.contains(key) {
            lines.push(format!("{key} = {value}"));
        }
    }
    let mut text = lines.join("\r\n");
    text.push_str("\r\n");
    std::fs::write(&path, text)?;
    Ok(passphrase)
}

// ---------------------------------------------------------------------------------------------
// Game.log

/// The address from the last `Local services server is running on <addr>` line.
fn log_telemetry_addr(channel: &Path) -> Option<String> {
    let bytes = std::fs::read(channel.join("Game.log")).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let re = Regex::new(r"Local services server is running on ([0-9.]+:[0-9]+)").ok()?;
    re.captures_iter(&text).last().map(|c| c[1].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enable_keeps_other_lines_and_replaces_keys() {
        let dir = std::env::temp_dir().join(format!("scc-test-{}", rand::random::<u32>()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            user_cfg_path(&dir),
            "r_DisplayInfo = 0\n; comment\nserver.game.telemetry.enabled = 0\n",
        )
        .unwrap();
        let pass = enable_telemetry(&dir, true).unwrap();
        assert_eq!(pass.len(), 32);
        let text = std::fs::read_to_string(user_cfg_path(&dir)).unwrap();
        let entries = parse_cfg(&text);
        assert_eq!(cfg_get(&entries, "r_DisplayInfo").as_deref(), Some("0"));
        assert_eq!(cfg_get(&entries, KEY_ENABLED).as_deref(), Some("1"));
        assert_eq!(cfg_get(&entries, KEY_ACTIONS).as_deref(), Some("1"));
        assert_eq!(read_passphrase(&dir).as_deref(), Some(pass.as_str()));
        assert!(text.contains("; comment"));
        assert_eq!(text.matches(KEY_ENABLED).count(), 1);
        // A second run keeps the same passphrase.
        assert_eq!(enable_telemetry(&dir, false).unwrap(), pass);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn parses_console_syntax() {
        let e = parse_cfg("server.game.telemetry.enabled 1\n");
        assert_eq!(cfg_get(&e, KEY_ENABLED).as_deref(), Some("1"));
    }
}
