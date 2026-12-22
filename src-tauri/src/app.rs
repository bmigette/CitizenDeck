//! Shared app state and the background loops: game watcher, frame pump, remote listener.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::{Mutex, RwLock};
use serde::Serialize;
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;

use crate::game::{self, GameInfo};
use crate::layouts;
use crate::logging::DebugLog;
use crate::settings::{self, DevicePrefs, Settings};
use crate::snapshot::{self, Snapshot};
use crate::telemetry::{Hub, Status};
use crate::uex::Uex;
use crate::update::{self, UpdateInfo};

/// Everything a client gets on each frame tick.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Live {
    pub seq: u64,
    pub snapshot: Snapshot,
    pub life: Option<LifeInfo>,
    pub session: Option<Session>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LifeInfo {
    pub seq: u64,
    pub last: &'static str,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Session {
    pub start_unix: u64,
    pub start_uec: f64,
}

pub struct PairCode {
    pub code: String,
    pub expires: std::time::Instant,
    pub attempts: u32,
}

pub struct App {
    pub settings: RwLock<Settings>,
    pub settings_path: PathBuf,
    pub hub: Arc<Hub>,
    pub uex: Arc<Uex>,
    pub layouts: layouts::Store,
    pub game: RwLock<GameInfo>,
    /// JSON messages for every connected client (layouts and state changes).
    pub bus: broadcast::Sender<String>,
    pub live: watch::Sender<Arc<Live>>,
    pub pairing: Mutex<Option<PairCode>>,
    pub remote_task: Mutex<Option<(u16, JoinHandle<()>)>>,
    /// Recent game events, shared by every device.
    pub events: Mutex<crate::events::Log>,
    /// Newer GitHub release, when one is available.
    pub update: RwLock<Option<UpdateInfo>>,
    /// File-backed debug logger, enabled by default.
    pub debug_log: DebugLog,
    /// The (demo, addr, passphrase) the hub runs with, to restart only on a change.
    applied: Mutex<Option<(bool, String, Option<String>)>>,
    pub force_demo: bool,
}

pub type SharedApp = Arc<App>;

#[derive(Serialize)]
pub struct StateView {
    pub version: &'static str,
    pub status: Status,
    pub game: GameInfo,
    pub demo: bool,
    pub debug_log: bool,
    pub log_path: PathBuf,
    pub manual_passphrase: bool,
    pub channel_override: Option<PathBuf>,
    pub cargo_scu: Option<u32>,
    pub local_prefs: DevicePrefs,
    pub remote: RemoteView,
    pub update: Option<UpdateInfo>,
}

#[derive(Serialize)]
pub struct RemoteView {
    pub enabled: bool,
    pub port: u16,
    pub url: Option<String>,
    pub devices: Vec<DeviceView>,
}

#[derive(Serialize)]
pub struct DeviceView {
    pub id: String,
    pub name: String,
    pub created_unix: u64,
    pub last_seen_unix: u64,
    pub prefs: DevicePrefs,
}

impl App {
    pub fn new(force_demo: bool, debug_log: DebugLog) -> SharedApp {
        let dir = settings::data_dir();
        let settings_path = dir.join("settings.json");
        let settings = settings::load(&settings_path);
        debug_log.set_enabled(settings.debug_log);
        let (bus, _) = broadcast::channel(64);
        let (live, _) = watch::channel(Arc::new(Live::default()));
        Arc::new(Self {
            settings: RwLock::new(settings),
            settings_path,
            hub: Arc::new(Hub::new()),
            uex: Uex::new(dir.clone()),
            layouts: layouts::Store::load(dir),
            game: RwLock::new(GameInfo::default()),
            bus,
            live,
            pairing: Mutex::new(None),
            remote_task: Mutex::new(None),
            events: Mutex::new(crate::events::Log::default()),
            update: RwLock::new(None),
            debug_log,
            applied: Mutex::new(None),
            force_demo,
        })
    }

    pub fn save_settings(&self) {
        if let Err(e) = settings::save_json(&self.settings_path, &*self.settings.read()) {
            tracing::warn!("could not save settings: {e:#}");
        }
    }

    pub fn state(&self) -> StateView {
        let s = self.settings.read();
        StateView {
            version: env!("CARGO_PKG_VERSION"),
            status: self.hub.status(),
            game: self.game.read().clone(),
            demo: s.demo || self.force_demo,
            debug_log: self.debug_log.is_enabled(),
            log_path: self.debug_log.path().to_path_buf(),
            manual_passphrase: s.manual_passphrase.is_some(),
            channel_override: s.channel_path.clone(),
            cargo_scu: s.uex.cargo_scu,
            local_prefs: s.local_prefs.clone(),
            remote: RemoteView {
                enabled: s.remote.enabled,
                port: s.remote.port,
                url: s.remote.enabled.then(|| lan_url(s.remote.port)).flatten(),
                devices: s
                    .remote
                    .devices
                    .iter()
                    .map(|d| DeviceView {
                        id: d.id.clone(),
                        name: d.name.clone(),
                        created_unix: d.created_unix,
                        last_seen_unix: d.last_seen_unix,
                        prefs: d.prefs.clone(),
                    })
                    .collect(),
            },
            update: self.update.read().clone(),
        }
    }

    /// Queries GitHub for a newer release and broadcasts if the status changed.
    pub async fn check_update(&self) -> anyhow::Result<Option<UpdateInfo>> {
        let found = update::fetch_latest(env!("CARGO_PKG_VERSION")).await?;
        let changed = {
            let mut slot = self.update.write();
            if *slot != found {
                *slot = found.clone();
                true
            } else {
                false
            }
        };
        if changed {
            self.broadcast_state();
        }
        Ok(found)
    }

    pub fn broadcast_state(&self) {
        let msg = serde_json::json!({ "t": "state", "state": self.state() });
        let _ = self.bus.send(msg.to_string());
    }

    pub fn broadcast_layouts(&self) {
        let msg = serde_json::json!({ "t": "layouts", "layouts": self.layouts.all() });
        let _ = self.bus.send(msg.to_string());
    }

    pub fn broadcast_action(&self, name: &str, status: &str) {
        let msg = serde_json::json!({ "t": "action", "name": name, "status": status });
        let _ = self.bus.send(msg.to_string());
    }

    pub fn broadcast_device_prefs(&self, device_id: Option<&str>, prefs: &DevicePrefs) {
        let msg = serde_json::json!({
            "t": "device_prefs",
            "device_id": device_id,
            "prefs": prefs,
        });
        let _ = self.bus.send(msg.to_string());
    }

    /// Reads the saved preferences for the local PC (`None`) or a paired device (`Some(id)`).
    pub fn device_prefs(&self, device_id: Option<&str>) -> Option<DevicePrefs> {
        let s = self.settings.read();
        match device_id {
            None => Some(s.local_prefs.clone()),
            Some(id) => s.remote.devices.iter().find(|d| d.id == id).map(|d| d.prefs.clone()),
        }
    }

    /// Updates and saves the preferences for the local PC (`None`) or a paired device (`Some(id)`).
    pub fn set_device_prefs(&self, device_id: Option<&str>, prefs: DevicePrefs) -> bool {
        {
            let mut s = self.settings.write();
            match device_id {
                None => s.local_prefs = prefs.clone(),
                Some(id) => {
                    let Some(dev) = s.remote.devices.iter_mut().find(|d| d.id == id) else {
                        return false;
                    };
                    dev.prefs = prefs.clone();
                }
            }
        }
        self.save_settings();
        self.broadcast_device_prefs(device_id, &prefs);
        self.broadcast_state();
        true
    }

    /// Re-reads the game folder and restarts telemetry when what it needs has changed.
    pub fn refresh_game(&self, force_restart: bool) {
        let (override_path, demo, manual, addr_override) = {
            let s = self.settings.read();
            (
                s.channel_path.clone(),
                s.demo || self.force_demo,
                s.manual_passphrase.clone(),
                s.telemetry_addr.clone(),
            )
        };
        let info = game::inspect(override_path.as_deref());
        let passphrase = info
            .selected
            .as_ref()
            .and_then(|c| game::read_passphrase(&c.path))
            .or(manual);
        let addr = addr_override
            .or_else(|| info.log_addr.clone())
            .unwrap_or_else(|| game::DEFAULT_ADDR.to_owned());
        *self.game.write() = info;

        let wanted = (demo, addr.clone(), passphrase.clone());
        let mut applied = self.applied.lock();
        if force_restart || applied.as_ref() != Some(&wanted) {
            let after_rejection = self.hub.status().connection == "unauthenticated";
            self.hub.start(demo, addr, passphrase, after_rejection);
            *applied = Some(wanted);
        }
    }

    /// Starts or stops the LAN listener to match the settings.
    pub fn sync_remote(self: &Arc<Self>) {
        let (enabled, port) = {
            let s = self.settings.read();
            (s.remote.enabled, s.remote.port)
        };
        let mut task = self.remote_task.lock();
        let running_port = task.as_ref().map(|(p, _)| *p);
        if enabled && running_port == Some(port) {
            return;
        }
        if let Some((_, handle)) = task.take() {
            handle.abort();
        }
        if enabled {
            let app = self.clone();
            *task = Some((
                port,
                tokio::spawn(async move {
                    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
                    if let Err(e) = crate::server::serve(app, addr).await {
                        tracing::error!("remote listener on {addr} failed: {e:#}");
                    }
                }),
            ));
        }
    }
}

pub fn lan_url(port: u16) -> Option<String> {
    let ip = local_ip_address::local_ip().ok()?;
    Some(format!("http://{ip}:{port}"))
}

/// Checks GitHub Releases shortly after startup and periodically thereafter.
pub fn spawn_update_checker(app: SharedApp) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        loop {
            match app.check_update().await {
                Ok(Some(info)) => tracing::info!("update available: {}", info.tag),
                Ok(None) => tracing::debug!("Citizen Deck is up to date"),
                Err(e) => tracing::debug!("update check skipped: {e:#}"),
            }
            tokio::time::sleep(update::CHECK_INTERVAL).await;
        }
    });
}

/// Watches the game folder every few seconds.
pub fn spawn_game_watcher(app: SharedApp) {
    tokio::spawn(async move {
        let mut last_state = String::new();
        loop {
            app.refresh_game(false);
            let state = serde_json::to_string(&app.state()).unwrap_or_default();
            if state != last_state {
                app.broadcast_state();
                last_state = state;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}

/// Turns the newest frame into a [`Live`] value ten times a second (and immediately on action updates).
pub fn spawn_pump(app: SharedApp) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        let frame_notify = app.hub.frame_notify();
        let mut seq: u64 = 0;
        let mut session: Option<Session> = None;
        loop {
            tokio::select! {
                _ = tick.tick() => {}
                _ = frame_notify.notified() => {}
            }
            let receivers = app.hub.receivers();
            let snapshot = {
                let frame = receivers.frames.borrow();
                let contract = receivers.contract.borrow();
                frame
                    .as_ref()
                    .map(|f| snapshot::build(f, &contract))
                    .unwrap_or_default()
            };
            if let Some(uec) = snapshot.fields.get("uec").and_then(|r| r.n) {
                if session.is_none() {
                    session = Some(Session {
                        start_unix: settings::now_unix(),
                        start_uec: uec,
                    });
                }
            }
            let life = {
                let l = receivers.life.borrow();
                l.last.map(|last| LifeInfo {
                    seq: l.seq,
                    last: match last {
                        sc_telemetry_client::LifeEvent::Died => "died",
                        sc_telemetry_client::LifeEvent::Revived => "revived",
                    },
                })
            };
            let current = app.live.borrow().clone();
            if current.snapshot != snapshot || current.life != life || current.session != session {
                let new_life = match (&current.life, &life) {
                    (prev, Some(l)) if prev.as_ref().map(|p| p.seq) != Some(l.seq) && current.seq > 0 => Some(l.last),
                    _ => None,
                };
                if current.seq > 0 {
                    let events = app.events.lock().diff(&current.snapshot, &snapshot, new_life);
                    for event in events {
                        let msg = serde_json::json!({ "t": "event", "event": event });
                        let _ = app.bus.send(msg.to_string());
                    }
                }
                seq += 1;
                app.live.send_replace(Arc::new(Live {
                    seq,
                    snapshot,
                    life,
                    session: session.clone(),
                }));
            }
        }
    });
}
