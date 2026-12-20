// Hide the console window in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod demo;
mod events;
mod game;
mod layouts;
mod logging;
mod server;
mod settings;
mod snapshot;
mod telemetry;
mod uex;
mod update;

use std::net::SocketAddr;

use tauri::{WebviewUrl, WebviewWindowBuilder};

struct Args {
    demo: bool,
    headless: bool,
}

fn args() -> Args {
    let all: Vec<String> = std::env::args().skip(1).collect();
    Args {
        demo: all.iter().any(|a| a == "--demo"),
        headless: all.iter().any(|a| a == "--headless"),
    }
}

/// Starts the core: game watcher, frame pump, UEX cache and the local server.
fn start_core(app: app::SharedApp) {
    app.refresh_game(true);
    app.uex.spawn_refresh();
    app::spawn_game_watcher(app.clone());
    app::spawn_pump(app.clone());
    app::spawn_update_checker(app.clone());
    app.sync_remote();
    let local = SocketAddr::from(([127, 0, 0, 1], settings::LOCAL_PORT));
    tokio::spawn(async move {
        if let Err(e) = server::serve(app, local).await {
            tracing::error!("local server on {local} failed: {e:#}. Is Citizen Deck already running?");
        }
    });
}

fn main() {
    let data_dir = settings::data_dir();
    let initial_settings = settings::load(&data_dir.join("settings.json"));
    let debug_log = logging::DebugLog::new(&data_dir, initial_settings.debug_log);
    debug_log.init_subscriber();
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        debug_log = debug_log.is_enabled(),
        log_path = %debug_log.path().display(),
        "starting Citizen Deck"
    );
    let args = args();

    if args.headless {
        // Server only, for development, screenshots and running on a second machine.
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        runtime.block_on(async {
            start_core(app::App::new(args.demo, debug_log));
            tracing::info!("headless: open http://127.0.0.1:{}", settings::LOCAL_PORT);
            let _ = tokio::signal::ctrl_c().await;
        });
        return;
    }

    let core = app::App::new(args.demo, debug_log);
    tauri::Builder::default()
        .setup(move |handle| {
            let app = core.clone();
            tauri::async_runtime::spawn(async move { start_core(app) });

            // The window loads the UI from our own server so desktop and remote devices run
            // the exact same code. In dev, Vite serves it with hot reload and proxies the API.
            let url = if cfg!(debug_assertions) {
                "http://localhost:5173".to_owned()
            } else {
                format!("http://127.0.0.1:{}", settings::LOCAL_PORT)
            };
            WebviewWindowBuilder::new(handle, "main", WebviewUrl::External(url.parse()?))
                .title("Citizen Deck")
                .inner_size(1440.0, 900.0)
                .min_inner_size(480.0, 360.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Citizen Deck");
}
