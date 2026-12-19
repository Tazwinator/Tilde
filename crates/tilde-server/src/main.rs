//! Tilde in a browser. Serves the built screens and answers
//! `POST /api/<command>` with the same JSON the desktop app's Tauri commands
//! give, by calling the same functions in `tilde_app`.
//!
//! Configured through the environment (all optional):
//!
//! - `TILDE_ADDR`       where to listen (default `0.0.0.0:8080`)
//! - `TILDE_DATA_DIR`   progress, backups and the speech cache (default `./data`)
//! - `TILDE_CONTENT_DB` the word database (default `./resources/content.db`)
//! - `TILDE_WEB_DIR`    the built UI, `npm run build`'s `build/` (default `./build`)
//! - `TILDE_PASSWORD`   asks the browser for this password (any user name)
//! - `TILDE_TTS_DIR`    where Piper and its voice are (see scripts/setup-tts.sh)
//!
//! There is one profile, as on the desktop. Without `TILDE_PASSWORD`, anyone
//! who can reach the port plays as you: keep it on a private network or
//! behind a reverse proxy that asks for a login.

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as UrlPath, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tilde_app::content::ContentDb;
use tilde_app::{backup, tts, AppState};
use tilde_core::types::{PlacementAnswer, RoundResult, SessionKind, Settings};
use tower_http::services::{ServeDir, ServeFile};

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Turns what a command returns into what the browser gets: `Ok` is the
/// value as JSON, `Err` the message, as Tauri does.
trait Reply {
    fn reply(self) -> Result<Value, String>;
}

struct Plain<T>(T);
impl<T: serde::Serialize> Reply for Plain<T> {
    fn reply(self) -> Result<Value, String> {
        serde_json::to_value(self.0).map_err(|e| e.to_string())
    }
}

struct Fallible<T>(Result<T, String>);
impl<T: serde::Serialize> Reply for Fallible<T> {
    fn reply(self) -> Result<Value, String> {
        self.0.and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
    }
}

/// One line per command: its arguments, as the screens name them (camelCase,
/// like Tauri), and whether it can fail. Arguments the screens leave out
/// are `None` when they are `Option`s, as with Tauri.
macro_rules! commands {
    ($( $name:ident ( $( $arg:ident : $ty:ty ),* ) $wrap:ident ),* $(,)?) => {
        /// `None` for a command that doesn't exist.
        fn dispatch(state: &AppState, cmd: &str, args: Value) -> Option<Result<Value, String>> {
            match cmd {
                $(
                    stringify!($name) => Some((|| {
                        #[derive(Deserialize)]
                        #[serde(rename_all = "camelCase")]
                        #[allow(dead_code)]
                        struct Args { $( $arg: $ty ),* }
                        #[allow(unused_variables)]
                        let args: Args = serde_json::from_value(args)
                            .map_err(|e| format!("{}: {e}", stringify!($name)))?;
                        $wrap(tilde_app::$name(state $(, args.$arg)*)).reply()
                    })()),
                )*
                _ => None,
            }
        }
    };
}

commands! {
    profile_get() Plain,
    session_start(kind: SessionKind) Plain,
    round_submit(session_id: i64, round_id: i64, result: RoundResult) Fallible,
    session_finish(session_id: i64) Plain,
    placement_status() Plain,
    placement_start() Plain,
    placement_submit(answers: Vec<PlacementAnswer>) Fallible,
    word_search(query: String, limit: i64) Plain,
    word_detail(word_id: i64) Plain,
    word_mark_known(word_id: i64) Fallible,
    word_reset(word_id: i64) Fallible,
    tts_speak(text: String) Plain,
    tts_info() Plain,
    content_credits() Plain,
    srt_import(title: String, text: String) Fallible,
    sentences_list(before_id: Option<i64>, limit: Option<i64>) Plain,
    sentence_add_to_deck(id: i64) Fallible,
    stats_get() Plain,
    settings_get() Plain,
    settings_set(settings: Settings) Fallible,
    badges_list() Plain,
    backup_folder() Plain,
    backup_export() Fallible,
    backup_import(bytes: Vec<u8>) Fallible,
    backup_restore(path: String) Fallible,
    progress_reset() Fallible,
}
// Not here on purpose: `backup_folder_set`. The backup folder is a path on
// the server, which a browser can't pick; mount a volume over the default
// one (`<data>/backups`) instead.

fn error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(Value::String(message.into()))).into_response()
}

async fn command(State(state): State<Arc<AppState>>, UrlPath(cmd): UrlPath<String>, body: axum::body::Bytes) -> Response {
    let args: Value = if body.is_empty() {
        Value::Object(Default::default())
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => return error(StatusCode::BAD_REQUEST, format!("{cmd}: {e}")),
        }
    };
    // Every command blocks (SQLite, speech, zip files): off the async threads.
    let answer = tokio::task::spawn_blocking(move || dispatch(&state, &cmd, args)).await;
    match answer {
        Ok(Some(Ok(value))) => Json(value).into_response(),
        Ok(Some(Err(message))) => error(StatusCode::UNPROCESSABLE_ENTITY, message),
        Ok(None) => error(StatusCode::NOT_FOUND, "No existe esa orden."),
        // A panicking command: the locks shrug off poisoning, so the next
        // one still works, as in the desktop app.
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "Tilde ha fallado al hacer eso."),
    }
}

#[derive(Deserialize)]
struct DownloadQuery {
    path: String,
}

/// A backup from the backup folder, as a download: what "show in folder" is
/// on the desktop. Only files directly inside that folder.
async fn backup_download(State(state): State<Arc<AppState>>, Query(q): Query<DownloadQuery>) -> Response {
    let folder = backup::folder(&state.app_dir);
    let wanted = PathBuf::from(&q.path);
    let inside = match (folder.canonicalize(), wanted.canonicalize()) {
        (Ok(folder), Ok(file)) => file.parent() == Some(folder.as_path()) && file.is_file(),
        _ => false,
    };
    if !inside {
        return error(StatusCode::NOT_FOUND, "No existe esa copia.");
    }
    let name = wanted.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "tilde-backup".into());
    match tokio::fs::read(&wanted).await {
        Ok(bytes) => {
            let disposition = format!("attachment; filename=\"{}\"", name.replace(['"', '\\'], "_"));
            let mut headers = HeaderMap::new();
            headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"));
            if let Ok(v) = HeaderValue::from_str(&disposition) {
                headers.insert(header::CONTENT_DISPOSITION, v);
            }
            (headers, Body::from(bytes)).into_response()
        }
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, format!("No se pudo leer la copia: {e}")),
    }
}

// ---------------------------------------------------------------------------
// Password
// ---------------------------------------------------------------------------

/// HTTP Basic auth with any user name: browsers (phones too) ask for it
/// themselves and remember it.
async fn require_password(State(password): State<Arc<String>>, request: Request, next: Next) -> Response {
    let given = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Basic "))
        .and_then(|b64| base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok())
        .and_then(|raw| String::from_utf8(raw).ok())
        .and_then(|pair| pair.split_once(':').map(|(_, p)| p.to_owned()));
    match given {
        Some(given) if same(given.as_bytes(), password.as_bytes()) => next.run(request).await,
        _ => (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"Tilde\", charset=\"UTF-8\"")],
            "Tilde necesita la contraseña.",
        )
            .into_response(),
    }
}

/// Compares without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---------------------------------------------------------------------------
// Startup
// ---------------------------------------------------------------------------

fn env_path(name: &str, default: &str) -> PathBuf {
    std::env::var_os(name).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

fn fail(message: impl std::fmt::Display) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn open_state(app_dir: &Path, content_db: &Path) -> AppState {
    let content = ContentDb::open(content_db)
        .unwrap_or_else(|e| fail(format!("Cannot open the word database at {}: {e}", content_db.display())));
    let opened = tilde_app::open_progress(app_dir).unwrap_or_else(|e| fail(format!("Cannot open the progress database: {e}")));
    if let Some(aside) = &opened.set_aside {
        eprintln!("{}", tilde_app::set_aside_message(aside, opened.recovered.as_ref()));
    }
    let tts = tts::Tts::discover(app_dir);
    AppState::new(content, opened.conn, tts, app_dir.to_path_buf())
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {}
        _ = term => {}
    }
}

#[tokio::main]
async fn main() {
    let addr = std::env::var("TILDE_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let app_dir = env_path("TILDE_DATA_DIR", "data");
    let content_db = env_path("TILDE_CONTENT_DB", "resources/content.db");
    let web_dir = env_path("TILDE_WEB_DIR", "build");
    let password = std::env::var("TILDE_PASSWORD").ok().filter(|p| !p.is_empty());

    std::fs::create_dir_all(&app_dir).unwrap_or_else(|e| fail(format!("Cannot create {}: {e}", app_dir.display())));
    // Held until the process ends: two servers (or a server and the desktop
    // app) on one data directory must not happen.
    let _lock = match tilde_app::lock_instance(&app_dir) {
        Ok(lock) => lock,
        Err(()) => fail(format!("Another Tilde is already using {}.", app_dir.display())),
    };
    if !web_dir.join("index.html").exists() {
        fail(format!("No built UI in {} (run `npm run build`, or set TILDE_WEB_DIR).", web_dir.display()));
    }

    let state = Arc::new(open_state(&app_dir, &content_db));
    {
        // What a killed run left half-written, as the desktop app does.
        let app_dir = app_dir.clone();
        std::thread::spawn(move || {
            let hour = std::time::Duration::from_secs(3600);
            if let Some(hour_ago) = std::time::SystemTime::now().checked_sub(hour) {
                backup::sweep_stale(&app_dir, &tts::cache_dir(&app_dir), &backup::folder(&app_dir), hour_ago);
            }
        });
    }

    let api = Router::new()
        .route("/api/backup_download", get(backup_download))
        .route("/api/{cmd}", post(command))
        // A restore carries a whole backup as JSON numbers.
        .layer(DefaultBodyLimit::max(256 * 1024 * 1024))
        .with_state(state);
    let screens = ServeDir::new(&web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    let mut app = api.fallback_service(screens);
    match password {
        Some(p) => app = app.layer(middleware::from_fn_with_state(Arc::new(p), require_password)),
        None => eprintln!("TILDE_PASSWORD is not set: anyone who can reach {addr} can use this Tilde."),
    }

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| fail(format!("Cannot listen on {addr}: {e}")));
    eprintln!("Tilde is on http://{addr} (data in {})", app_dir.display());
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
        .unwrap_or_else(|e| fail(e));
}
