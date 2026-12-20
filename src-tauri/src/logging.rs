//! File-backed debug logging stored in `%APPDATA%\CitizenDeck\logs\citizen-deck.log`.
//! Enabled by default and toggleable at runtime from Settings without restarting.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone)]
pub struct DebugLog {
    path: PathBuf,
    enabled: Arc<AtomicBool>,
    file: Arc<Mutex<Option<File>>>,
}

impl DebugLog {
    pub fn new(data_dir: &Path, enabled: bool) -> Self {
        let dir = data_dir.join("logs");
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("citizen-deck.log");
        let file = if enabled { open_log(&path) } else { None };
        Self {
            path,
            enabled: Arc::new(AtomicBool::new(enabled)),
            file: Arc::new(Mutex::new(file)),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        let mut slot = self.file.lock();
        if enabled {
            if slot.is_none() {
                *slot = open_log(&self.path);
            }
        } else {
            *slot = None;
        }
    }

    /// Initializes the global tracing subscriber with both stderr output and the file layer.
    pub fn init_subscriber(&self) {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| "info,citizen_deck=debug".into());

        let file_layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_target(true)
            .with_writer(self.clone());

        let stderr_layer = tracing_subscriber::fmt::layer().with_writer(io::stderr);

        let _ = tracing_subscriber::registry()
            .with(filter)
            .with(stderr_layer)
            .with(file_layer)
            .try_init();
    }

    fn write_bytes(&self, buf: &[u8]) -> io::Result<usize> {
        if !self.enabled.load(Ordering::Relaxed) {
            return Ok(buf.len());
        }
        let mut slot = self.file.lock();
        if slot.is_none() {
            *slot = open_log(&self.path);
        }
        if let Some(file) = slot.as_mut() {
            let _ = file.write_all(buf);
            let _ = file.flush();
            if file.metadata().map(|m| m.len()).unwrap_or(0) >= MAX_LOG_BYTES {
                *slot = None;
                rotate_log(&self.path);
                *slot = open_log(&self.path);
            }
        }
        Ok(buf.len())
    }
}

pub struct LogWriter(DebugLog);

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write_bytes(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for DebugLog {
    type Writer = LogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LogWriter(self.clone())
    }
}

fn open_log(path: &Path) -> Option<File> {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(path).map(|m| m.len()).unwrap_or(0) >= MAX_LOG_BYTES {
        rotate_log(path);
    }
    OpenOptions::new().create(true).append(true).open(path).ok()
}

fn rotate_log(path: &Path) {
    let backup = path.with_extension("log.1");
    let _ = fs::remove_file(&backup);
    let _ = fs::rename(path, &backup);
}

/// Opens the log folder in the OS file manager so the user can inspect or share the log.
pub fn open_log_dir(path: &Path) -> anyhow::Result<()> {
    let dir = path.parent().unwrap_or(path);
    let _ = fs::create_dir_all(dir);
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer").arg(dir).spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(dir).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(dir).spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_toggles_debug_log() {
        let dir = std::env::temp_dir().join(format!("citizen-deck-log-test-{}", rand::random::<u32>()));
        let log = DebugLog::new(&dir, true);
        assert!(log.is_enabled());
        let mut w = log.make_writer();
        w.write_all(b"first line\n").unwrap();
        assert!(fs::read_to_string(log.path()).unwrap().contains("first line"));

        log.set_enabled(false);
        assert!(!log.is_enabled());
        w.write_all(b"suppressed line\n").unwrap();
        assert!(!fs::read_to_string(log.path()).unwrap().contains("suppressed line"));

        log.set_enabled(true);
        w.write_all(b"resumed line\n").unwrap();
        assert!(fs::read_to_string(log.path()).unwrap().contains("resumed line"));

        let _ = fs::remove_dir_all(&dir);
    }
}
