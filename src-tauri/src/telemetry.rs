//! Owns the telemetry task (live game or demo) and the channels the rest of the app reads.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::{Mutex, RwLock};
use sc_telemetry_client::{
    stream, trigger_game_action, ConnectionStatus, Dial, Passphrase, Receivers,
};
use serde::Serialize;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::demo;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Live,
    Demo,
    /// No passphrase known: nothing to connect with yet.
    NeedsSetup,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub mode: Mode,
    /// `connecting`, `connected`, `disconnected`, `unauthenticated`.
    pub connection: &'static str,
    pub last_error: Option<String>,
    pub addr: Option<String>,
}

enum Task {
    Live(sc_telemetry_client::GameTask),
    Demo(JoinHandle<()>),
    None,
}

impl Task {
    fn stop(&self) {
        match self {
            Task::Live(t) => t.abort(),
            Task::Demo(h) => h.abort(),
            Task::None => {}
        }
    }
}

pub struct Hub {
    receivers: RwLock<Receivers>,
    task: Mutex<Task>,
    mode: RwLock<Mode>,
    addr: RwLock<Option<String>>,
    last_trigger: Mutex<HashMap<String, Instant>>,
    demo_started: Mutex<Option<tokio::time::Instant>>,
    demo_state: Arc<Mutex<demo::DemoState>>,
    demo_notify: Arc<Notify>,
    frame_notify: Arc<Notify>,
}

#[derive(Debug, Serialize)]
pub struct ActionInfo {
    pub name: String,
    pub category: String,
    pub holdable: bool,
}

impl Hub {
    pub fn new() -> Self {
        let (_, receivers) = stream::channels();
        Self {
            receivers: RwLock::new(receivers),
            task: Mutex::new(Task::None),
            mode: RwLock::new(Mode::NeedsSetup),
            addr: RwLock::new(None),
            last_trigger: Mutex::new(HashMap::new()),
            demo_started: Mutex::new(None),
            demo_state: Arc::new(Mutex::new(demo::DemoState::default())),
            demo_notify: Arc::new(Notify::new()),
            frame_notify: Arc::new(Notify::new()),
        }
    }

    pub fn frame_notify(&self) -> Arc<Notify> {
        self.frame_notify.clone()
    }

    /// Seconds into the demo loop, for timed screenshots. `None` outside demo mode.
    pub fn demo_phase(&self) -> Option<f32> {
        self.demo_started
            .lock()
            .map(|start| start.elapsed().as_secs_f32() % demo::LOOP_SECS)
    }

    pub fn receivers(&self) -> Receivers {
        self.receivers.read().clone()
    }

    /// (Re)starts the telemetry source. `after_rejection` waits before the first call, because
    /// the game refuses every call for up to a second after a wrong passphrase.
    pub fn start(&self, demo_mode: bool, addr: String, passphrase: Option<String>, after_rejection: bool) {
        let mut task = self.task.lock();
        task.stop();
        let (senders, receivers) = stream::channels();
        *self.receivers.write() = receivers;

        if demo_mode {
            *self.mode.write() = Mode::Demo;
            *self.addr.write() = None;
            let start = tokio::time::Instant::now();
            *self.demo_started.lock() = Some(start);
            *self.demo_state.lock() = demo::DemoState::default();
            tracing::info!("telemetry hub started in demo mode");
            *task = Task::Demo(tokio::spawn(demo::run(
                senders,
                start,
                self.demo_state.clone(),
                self.demo_notify.clone(),
                self.frame_notify.clone(),
            )));
            return;
        }
        *self.demo_started.lock() = None;

        let passphrase = passphrase.and_then(|p| Passphrase::parse(&p).ok().flatten());
        let Some(passphrase) = passphrase else {
            *self.mode.write() = Mode::NeedsSetup;
            *self.addr.write() = None;
            *task = Task::None;
            tracing::debug!("telemetry hub waiting for setup (no passphrase)");
            return;
        };
        *self.mode.write() = Mode::Live;
        *self.addr.write() = Some(addr.clone());
        tracing::info!("telemetry hub connecting to live endpoint {addr}");
        *task = Task::Live(stream::spawn(
            Dial {
                addr,
                passphrase: Some(passphrase),
                after_rejection,
                fast_until: Some(tokio::time::Instant::now() + Duration::from_secs(30)),
            },
            senders,
        ));
    }

    pub fn status(&self) -> Status {
        let status = self.receivers.read().status.borrow().clone();
        let (connection, last_error) = match status {
            ConnectionStatus::Connected => ("connected", None),
            ConnectionStatus::Connecting => ("connecting", None),
            ConnectionStatus::Unauthenticated => ("unauthenticated", None),
            ConnectionStatus::Stale => ("connecting", None),
            ConnectionStatus::Disconnected { last_error } => ("disconnected", last_error),
        };
        Status {
            mode: *self.mode.read(),
            connection,
            last_error,
            addr: self.addr.read().clone(),
        }
    }

    pub fn actions(&self) -> Vec<ActionInfo> {
        self.receivers
            .read()
            .actions
            .borrow()
            .as_ref()
            .map(|list| {
                list.iter()
                    .map(|a| ActionInfo {
                        name: a.action_name.clone(),
                        category: a.category.clone(),
                        holdable: a.holdable,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Triggers one game action that the player pressed. Never call this from telemetry.
    pub async fn trigger(&self, name: &str, hold_ms: Option<u32>) -> Result<&'static str, String> {
        if !self.actions().iter().any(|a| a.name == name) {
            return Err("action_not_available".to_owned());
        }
        {
            // The game rate-limits a repeat of the same action within 200 ms.
            let mut last = self.last_trigger.lock();
            let now = Instant::now();
            if last
                .get(name)
                .is_some_and(|t| now.duration_since(*t) < Duration::from_millis(250))
            {
                return Ok("rate_limited");
            }
            last.insert(name.to_owned(), now);
        }
        if *self.mode.read() == Mode::Demo {
            self.demo_state.lock().apply_action(name);
            self.demo_notify.notify_one();
            tracing::debug!(action = name, hold_ms = ?hold_ms, "triggered demo action");
            return Ok("ok");
        }
        let link = self.receivers.read().channel.borrow().clone();
        let Some(link) = link else {
            return Err("not_connected".to_owned());
        };
        let hold = hold_ms.map(|ms| ms.min(10_000));
        let status = trigger_game_action(&link, name, hold)
            .await
            .map_err(|e| e.to_string())?;
        let mapped = match status.as_str_name() {
            "TRIGGER_GAME_ACTION_STATUS_OK" => "ok",
            "TRIGGER_GAME_ACTION_STATUS_UNKNOWN_ACTION" => "unknown_action",
            "TRIGGER_GAME_ACTION_STATUS_MAP_INACTIVE" => "map_inactive",
            "TRIGGER_GAME_ACTION_STATUS_RATE_LIMITED" => "rate_limited",
            "TRIGGER_GAME_ACTION_STATUS_HOLD_NOT_ALLOWED" => "hold_not_allowed",
            "TRIGGER_GAME_ACTION_STATUS_FILTERED" => "filtered",
            _ => "failed",
        };
        tracing::debug!(action = name, hold_ms = ?hold, status = mapped, "triggered live action");
        Ok(mapped)
    }
}

