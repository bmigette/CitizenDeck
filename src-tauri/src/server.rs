//! HTTP + WebSocket server. The desktop window uses it on 127.0.0.1; paired phones and tablets
//! use it on the LAN listener when the player turns remote access on.
//!
//! Access levels:
//! - **local**: loopback peer, localhost Host header, and no foreign Origin (blocks other web
//!   pages and DNS rebinding). Full access.
//! - **device**: a paired device token. Dashboards, layouts and deck buttons; no settings.
//! - **anonymous**: the UI files and the pairing claim only.

use std::collections::BTreeMap;
use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use rand::Rng;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::app::{lan_url, PairCode, SharedApp};
use crate::settings::{now_unix, DevicePrefs, LayoutRule, PairedDevice};

#[derive(RustEmbed)]
#[folder = "../dist"]
struct Assets;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Access {
    Local,
    Device,
    Anonymous,
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn is_local_host(value: &str) -> bool {
    let host = value
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("tauri://");
    let host = host.rsplit_once(':').map_or(host, |(h, port)| {
        if port.chars().all(|c| c.is_ascii_digit()) { h } else { host }
    });
    matches!(host, "127.0.0.1" | "localhost" | "[::1]" | "tauri.localhost")
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Identity {
    Local,
    Device(String),
    Anonymous,
}

impl Identity {
    fn access(&self) -> Access {
        match self {
            Identity::Local => Access::Local,
            Identity::Device(_) => Access::Device,
            Identity::Anonymous => Access::Anonymous,
        }
    }

    fn device_id(&self) -> Option<&str> {
        match self {
            Identity::Device(id) => Some(id.as_str()),
            _ => None,
        }
    }
}

fn identify(app: &SharedApp, peer: SocketAddr, headers: &HeaderMap, query_token: Option<&str>) -> Identity {
    let header_str = |name: header::HeaderName| headers.get(name).and_then(|v| v.to_str().ok());
    if peer.ip().is_loopback()
        && header_str(header::HOST).is_some_and(is_local_host)
        && header_str(header::ORIGIN).is_none_or(is_local_host)
    {
        return Identity::Local;
    }
    let token = header_str(header::AUTHORIZATION)
        .and_then(|v| v.strip_prefix("Bearer "))
        .or(query_token);
    if let Some(token) = token {
        let hash = hash_token(token);
        let s = app.settings.read();
        if s.remote.enabled {
            if let Some(d) = s.remote.devices.iter().find(|d| d.token_hash == hash) {
                return Identity::Device(d.id.clone());
            }
        }
    }
    Identity::Anonymous
}

fn access(app: &SharedApp, peer: SocketAddr, headers: &HeaderMap, query_token: Option<&str>) -> Access {
    identify(app, peer, headers, query_token).access()
}

type ApiResult = Result<Response, (StatusCode, Json<Value>)>;

fn fail(code: StatusCode, error: &str) -> (StatusCode, Json<Value>) {
    (code, Json(json!({ "error": error })))
}

fn require(level: Access, needed: Access) -> Result<(), (StatusCode, Json<Value>)> {
    let ok = match needed {
        Access::Local => level == Access::Local,
        Access::Device => level != Access::Anonymous,
        Access::Anonymous => true,
    };
    if ok {
        Ok(())
    } else {
        Err(fail(StatusCode::UNAUTHORIZED, "unauthorized"))
    }
}

macro_rules! guard {
    ($app:expr, $peer:expr, $headers:expr, $needed:expr) => {
        require(access(&$app, $peer, &$headers, None), $needed)?
    };
}

pub fn router(app: SharedApp) -> Router {
    Router::new()
        .route("/api/whoami", get(whoami))
        .route("/api/state", get(state))
        .route("/api/demo", get(demo_phase))
        .route("/api/fields", get(fields))
        .route("/api/actions", get(actions))
        .route("/api/action", post(trigger))
        .route("/api/layouts", get(layouts_all))
        .route("/api/layouts/reset", post(layouts_reset))
        .route("/api/layouts/{id}", put(layout_put).delete(layout_delete))
        .route("/api/device/prefs", get(device_prefs_get).put(device_prefs_put))
        .route("/api/devices/{id}/prefs", put(remote_device_prefs_put))
        .route("/api/ships", get(ships))
        .route("/api/trade", get(trade))
        .route("/api/game/enable", post(game_enable))
        .route("/api/settings", post(settings_update))
        .route("/api/remote", post(remote_update))
        .route("/api/pair/start", post(pair_start))
        .route("/api/pair/claim", post(pair_claim))
        .route("/api/devices/{id}", delete(device_delete))
        .route("/api/update/check", post(update_check))
        .route("/api/update/open", post(update_open))
        .route("/api/logs/open", post(logs_open))
        .route("/ws", get(ws))
        .fallback(static_file)
        .with_state(app)
}

pub async fn serve(app: SharedApp, addr: SocketAddr) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("listening on http://{addr}");
    axum::serve(
        listener,
        router(app).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------

async fn whoami(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Json<Value> {
    let level = access(&app, peer, &headers, None);
    Json(json!({ "access": format!("{level:?}").to_lowercase() }))
}

async fn state(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    Ok(Json(app.state()).into_response())
}

/// Seconds into the demo loop (used by scripts/screenshots.mjs).
async fn demo_phase(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    Ok(Json(json!({ "phase": app.hub.demo_phase() })).into_response())
}

async fn fields(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    Ok(Json(crate::snapshot::field_infos()).into_response())
}

async fn actions(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    Ok(Json(app.hub.actions()).into_response())
}

#[derive(Deserialize)]
struct TriggerBody {
    name: String,
    hold_ms: Option<u32>,
}

/// Fired by a button or toggle the player pressed on any device. One press, one action: no macros.
async fn trigger(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<TriggerBody>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    match app.hub.trigger(&body.name, body.hold_ms).await {
        Ok(status) => {
            app.broadcast_action(&body.name, status);
            Ok(Json(json!({ "status": status })).into_response())
        }
        Err(error) => {
            tracing::warn!(action = %body.name, error = %error, "action trigger rejected");
            Err(fail(StatusCode::CONFLICT, &error))
        }
    }
}

async fn layouts_all(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    Ok(Json(app.layouts.all()).into_response())
}

async fn layout_put(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut layout): Json<Value>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    if !layout.is_object() || serde_json::to_vec(&layout).map_or(0, |b| b.len()) > 512 * 1024 {
        return Err(fail(StatusCode::BAD_REQUEST, "invalid_layout"));
    }
    layout["id"] = Value::String(id);
    app.layouts
        .upsert(layout)
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    app.broadcast_layouts();
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn layout_delete(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    app.layouts
        .delete(&id)
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    app.broadcast_layouts();
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn layouts_reset(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    app.layouts
        .reset()
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    app.broadcast_layouts();
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn sanitize_prefs(mut prefs: DevicePrefs) -> Result<DevicePrefs, (StatusCode, Json<Value>)> {
    if prefs.rules.len() > 64 {
        return Err(fail(StatusCode::BAD_REQUEST, "too_many_rules"));
    }
    prefs.layout_id = prefs
        .layout_id
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty());
    prefs.rules = prefs
        .rules
        .into_iter()
        .map(|mut r| {
            r.id = r.id.trim().chars().take(64).collect();
            r.layout_id = r.layout_id.trim().chars().take(64).collect();
            r.trigger = r.trigger.trim().chars().take(32).collect();
            r.value = r.value.trim().chars().take(120).collect();
            LayoutRule { ..r }
        })
        .filter(|r| !r.id.is_empty() && !r.layout_id.is_empty() && !r.trigger.is_empty())
        .collect();
    Ok(prefs)
}

async fn device_prefs_get(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    let id = identify(&app, peer, &headers, None);
    require(id.access(), Access::Device)?;
    let prefs = app.device_prefs(id.device_id()).unwrap_or_default();
    Ok(Json(prefs).into_response())
}

async fn device_prefs_put(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<DevicePrefs>,
) -> ApiResult {
    let id = identify(&app, peer, &headers, None);
    require(id.access(), Access::Device)?;
    let prefs = sanitize_prefs(body)?;
    if !app.set_device_prefs(id.device_id(), prefs.clone()) {
        return Err(fail(StatusCode::NOT_FOUND, "device_not_found"));
    }
    Ok(Json(prefs).into_response())
}

async fn remote_device_prefs_put(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(target): Path<String>,
    Json(body): Json<DevicePrefs>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    let prefs = sanitize_prefs(body)?;
    let device_id = if target == "local" { None } else { Some(target.as_str()) };
    if !app.set_device_prefs(device_id, prefs.clone()) {
        return Err(fail(StatusCode::NOT_FOUND, "device_not_found"));
    }
    Ok(Json(prefs).into_response())
}

async fn ships(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    let mut names = app.uex.vehicle_names();
    let live_ship = app
        .live
        .borrow()
        .snapshot
        .fields
        .get("veh_name")
        .and_then(|r| r.s.as_deref().or(Some(r.x.as_str())))
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "—")
        .map(str::to_owned);
    if let Some(ship) = live_ship {
        if !names.iter().any(|n| n.eq_ignore_ascii_case(&ship)) {
            names.insert(0, ship);
        }
    }
    Ok(Json(names).into_response())
}

#[derive(Deserialize)]
struct TradeQuery {
    /// Place names, outermost first, joined with `|`.
    places: String,
    ship: Option<String>,
    cargo: Option<f64>,
    budget: Option<f64>,
}

async fn trade(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<TradeQuery>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Device);
    let places: Vec<String> = q.places.split('|').filter(|p| !p.is_empty()).map(str::to_owned).collect();
    let cargo = q
        .cargo
        .or_else(|| app.settings.read().uex.cargo_scu.map(f64::from));
    let report = app.uex.suggest(&places, q.ship.as_deref(), cargo, q.budget);
    Ok(Json(report).into_response())
}

#[derive(Deserialize)]
struct EnableBody {
    #[serde(default)]
    actions: bool,
}

/// Writes the telemetry keys to `user.cfg`, after the player agreed in the UI.
async fn game_enable(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<EnableBody>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    let channel = app.game.read().selected.clone();
    let Some(channel) = channel else {
        return Err(fail(StatusCode::NOT_FOUND, "game_not_found"));
    };
    crate::game::enable_telemetry(&channel.path, body.actions)
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    app.refresh_game(true);
    app.broadcast_state();
    Ok(Json(app.state()).into_response())
}

#[derive(Deserialize)]
struct SettingsBody {
    channel_path: Option<Option<String>>,
    manual_passphrase: Option<Option<String>>,
    telemetry_addr: Option<Option<String>>,
    demo: Option<bool>,
    debug_log: Option<bool>,
    cargo_scu: Option<Option<u32>>,
}

async fn settings_update(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<SettingsBody>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    {
        let mut s = app.settings.write();
        let clean = |v: Option<String>| v.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        if let Some(v) = body.channel_path {
            s.channel_path = clean(v).map(Into::into);
        }
        if let Some(v) = body.manual_passphrase {
            s.manual_passphrase = clean(v);
        }
        if let Some(v) = body.telemetry_addr {
            s.telemetry_addr = clean(v);
        }
        if let Some(v) = body.demo {
            s.demo = v;
        }
        if let Some(v) = body.debug_log {
            s.debug_log = v;
            app.debug_log.set_enabled(v);
        }
        if let Some(v) = body.cargo_scu {
            s.uex.cargo_scu = v.filter(|c| *c > 0);
        }
    }
    app.save_settings();
    app.refresh_game(false);
    app.broadcast_state();
    Ok(Json(app.state()).into_response())
}

#[derive(Deserialize)]
struct RemoteBody {
    enabled: bool,
    port: Option<u16>,
}

async fn remote_update(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RemoteBody>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    {
        let mut s = app.settings.write();
        s.remote.enabled = body.enabled;
        if let Some(port) = body.port.filter(|p| *p >= 1024 && *p != crate::settings::LOCAL_PORT) {
            s.remote.port = port;
        }
    }
    app.save_settings();
    app.sync_remote();
    app.broadcast_state();
    Ok(Json(app.state()).into_response())
}

async fn pair_start(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    let (enabled, port) = {
        let s = app.settings.read();
        (s.remote.enabled, s.remote.port)
    };
    if !enabled {
        return Err(fail(StatusCode::CONFLICT, "remote_disabled"));
    }
    let code = format!("{:06}", rand::rng().random_range(0..1_000_000));
    *app.pairing.lock() = Some(PairCode {
        code: code.clone(),
        expires: std::time::Instant::now() + std::time::Duration::from_secs(300),
        attempts: 0,
    });
    let url = lan_url(port).map(|base| format!("{base}/#pair={code}"));
    Ok(Json(json!({ "code": code, "url": url, "expires_in": 300 })).into_response())
}

#[derive(Deserialize)]
struct ClaimBody {
    code: String,
    name: String,
}

async fn pair_claim(State(app): State<SharedApp>, Json(body): Json<ClaimBody>) -> ApiResult {
    if !app.settings.read().remote.enabled {
        return Err(fail(StatusCode::CONFLICT, "remote_disabled"));
    }
    {
        let mut pairing = app.pairing.lock();
        let Some(pending) = pairing.as_mut() else {
            return Err(fail(StatusCode::FORBIDDEN, "no_pairing"));
        };
        if pending.expires < std::time::Instant::now() || pending.attempts >= 5 {
            *pairing = None;
            return Err(fail(StatusCode::FORBIDDEN, "code_expired"));
        }
        if pending.code != body.code.trim() {
            pending.attempts += 1;
            return Err(fail(StatusCode::FORBIDDEN, "wrong_code"));
        }
        *pairing = None;
    }
    let token = hex::encode(rand::rng().random::<[u8; 32]>());
    let name: String = body.name.chars().filter(|c| !c.is_control()).take(40).collect();
    let device = PairedDevice {
        id: hex::encode(rand::rng().random::<[u8; 6]>()),
        name: if name.trim().is_empty() { "Device".to_owned() } else { name },
        token_hash: hash_token(&token),
        created_unix: now_unix(),
        last_seen_unix: now_unix(),
        prefs: DevicePrefs::default(),
    };
    app.settings.write().remote.devices.push(device);
    app.save_settings();
    app.broadcast_state();
    Ok(Json(json!({ "token": token })).into_response())
}

async fn device_delete(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    app.settings.write().remote.devices.retain(|d| d.id != id);
    app.save_settings();
    app.broadcast_state();
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn update_check(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    match app.check_update().await {
        Ok(update) => Ok(Json(json!({ "update": update })).into_response()),
        Err(e) => Err(fail(StatusCode::BAD_GATEWAY, &e.to_string())),
    }
}

async fn update_open(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    let url = app
        .update
        .read()
        .as_ref()
        .map(|u| u.url.clone())
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, "no_update"))?;
    crate::update::open_release_url(&url)
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn logs_open(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> ApiResult {
    guard!(app, peer, headers, Access::Local);
    crate::logging::open_log_dir(app.debug_log.path())
        .map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

// ---------------------------------------------------------------------------------------------
// WebSocket: full state on connect, then frame diffs and bus messages.

#[derive(Deserialize)]
struct WsQuery {
    token: Option<String>,
}

async fn ws(
    State(app): State<SharedApp>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(q): Query<WsQuery>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let identity = identify(&app, peer, &headers, q.token.as_deref());
    if identity == Identity::Anonymous {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if let Identity::Device(ref dev_id) = identity {
        let mut s = app.settings.write();
        if let Some(d) = s.remote.devices.iter_mut().find(|d| d.id == *dev_id) {
            d.last_seen_unix = now_unix();
        }
        drop(s);
        app.save_settings();
    }
    upgrade.on_upgrade(move |socket| client(app, socket, identity))
}

async fn client(app: SharedApp, mut socket: WebSocket, identity: Identity) {
    let level = identity.access();
    let device_prefs = app.device_prefs(identity.device_id()).unwrap_or_default();
    let hello = json!({
        "t": "hello",
        "access": format!("{level:?}").to_lowercase(),
        "device_id": identity.device_id(),
        "device_prefs": device_prefs,
        "state": app.state(),
        "layouts": app.layouts.all(),
        "events": app.events.lock().recent(),
        "fields": crate::snapshot::field_infos(),
    });
    if socket.send(Message::text(hello.to_string())).await.is_err() {
        return;
    }
    let mut bus = app.bus.subscribe();
    let mut live = app.live.subscribe();
    let mut sent: BTreeMap<&'static str, crate::snapshot::Reading> = BTreeMap::new();
    let mut first = true;
    loop {
        tokio::select! {
            changed = live.changed() => {
                if changed.is_err() { return; }
                let current = live.borrow_and_update().clone();
                let snap = &current.snapshot;
                let mut fields = serde_json::Map::new();
                for (id, reading) in &snap.fields {
                    if first || sent.get(id) != Some(reading) {
                        fields.insert((*id).to_owned(), serde_json::to_value(reading).unwrap_or_default());
                    }
                }
                let removed: Vec<&str> = sent.keys().filter(|k| !snap.fields.contains_key(*k)).copied().collect();
                let msg = json!({
                    "t": "frame",
                    "full": first,
                    "seq": current.seq,
                    "fields": fields,
                    "removed": removed,
                    "location": snap.location,
                    "quantum": snap.quantum,
                    "contract": snap.contract,
                    "game_state": snap.game_state,
                    "menu_open": snap.menu_open,
                    "has_actor": snap.has_actor,
                    "has_vehicle": snap.has_vehicle,
                    "life": current.life,
                    "session": current.session,
                });
                sent = snap.fields.clone();
                first = false;
                if socket.send(Message::text(msg.to_string())).await.is_err() { return; }
            }
            msg = bus.recv() => {
                match msg {
                    Ok(text) => {
                        if socket.send(Message::text(text)).await.is_err() { return; }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                    Err(_) => return,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                    _ => {}
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------

async fn static_file(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let (file, served) = match Assets::get(path) {
        Some(file) => (file, path),
        None => match Assets::get("index.html") {
            Some(file) => (file, "index.html"),
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    "UI not built: run `npm run build` first.",
                )
                    .into_response()
            }
        },
    };
    let mime = mime_guess::from_path(served).first_or_octet_stream();
    let cache = if served.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    Response::builder()
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::CACHE_CONTROL, cache)
        .body(Body::from(file.data.into_owned()))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use super::is_local_host;

    #[test]
    fn local_hosts() {
        assert!(is_local_host("127.0.0.1:47800"));
        assert!(is_local_host("localhost:5173"));
        assert!(is_local_host("http://localhost:5173"));
        assert!(!is_local_host("evil.example:47800"));
        assert!(!is_local_host("http://192.168.1.10:47801"));
        assert!(!is_local_host("127.0.0.1.evil.example"));
    }
}

