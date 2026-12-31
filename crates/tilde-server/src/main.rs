//! Tilde in a browser. Serves the built screens and answers
//! `POST /api/<command>` with the same JSON the desktop app's Tauri commands
//! give, by calling the same functions in `tilde_app`.
//!
//! Configured through the environment (all optional):
//!
//! - `TILDE_ADDR`       where to listen, an address or a name and a port (default `0.0.0.0:8080`)
//! - `TILDE_DATA_DIR`   progress, backups and the speech cache (default `./data`)
//! - `TILDE_CONTENT_DB` the word database (default `./resources/content.db`)
//! - `TILDE_WEB_DIR`    the built UI, `npm run build`'s `build/` (default `./build`)
//! - `TILDE_PASSWORD`   asks the browser for this password (any user name)
//! - `TILDE_TTS_DIR`    where Piper and its voice are (see scripts/setup-tts.sh),
//!   and in `hearing/` the speech recogniser (scripts/setup-hearing.sh)
//! - `TILDE_VERSION`    what `/healthz` says is running (the image sets the commit)
//! - `TILDE_NTFY_URL`, `TILDE_NTFY_TOPIC`, `TILDE_NTFY_TOKEN` where to send
//!   messages for the player's phone (none, unless all three are set)
//!
//! `tilde-server healthcheck` asks a server running with the same settings
//! whether it is well, for the container's health check. `tilde-server
//! test-message` sends the phone a message. `tilde-server hear <dir>` is what
//! the server starts to listen to the player (`tilde_app::hearing`).
//!
//! There is one profile, as on the desktop. Without `TILDE_PASSWORD`, anyone
//! who can reach the port plays as you: keep it on a private network or
//! behind a reverse proxy that asks for a login.

mod ntfy;

use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Path as UrlPath, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use ntfy::Ntfy;
use serde::Deserialize;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tilde_app::content::ContentDb;
use tilde_app::{backup, hearing, tts, AppState};
use tilde_core::types::{PieceLine, PlacementAnswer, RoundResult, SessionKind, Settings, TopicShare, UndoReason};
use tower_http::services::{ServeDir, ServeFile};

/// What the request handlers share.
struct Server {
    app: AppState,
    /// Sessions in progress are in memory, so a restart (an update, say)
    /// forgets them. Ids start here, above any that an earlier run gave out,
    /// which is how a session cut off by the restart is told apart.
    first_session: i64,
    version: String,
    phone: Option<Ntfy>,
    /// The latest automatic backup failed, and the phone knows.
    backup_failing: AtomicBool,
}

impl Server {
    fn new(app: AppState, version: String, phone: Option<Ntfy>) -> Server {
        let first_session = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |t| t.as_millis() as i64);
        app.next_session.store(first_session, Ordering::SeqCst);
        Server { app, first_session, version, phone, backup_failing: AtomicBool::new(false) }
    }

    /// Tells the phone that the automatic backups have stopped working: once,
    /// and not again until one has worked.
    fn watch_backups(&self) {
        let problem = self.app.backup_error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
        let known = self.backup_failing.swap(problem.is_some(), Ordering::SeqCst);
        if let (Some(phone), Some(problem), false) = (&self.phone, problem, known) {
            phone.send_soon(ntfy::backup_failed(&problem.message));
        }
    }
}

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
    session_start(kind: SessionKind, can_record: Option<bool>) Plain,
    round_submit(session_id: i64, round_id: i64, result: RoundResult) Fallible,
    round_undo(session_id: i64, round_id: i64, reason: Option<UndoReason>) Fallible,
    session_finish(session_id: i64) Plain,
    progress_get() Plain,
    progress_words() Plain,
    gifts_list() Plain,
    disputed_list() Plain,
    disputed_remove(id: i64) Fallible,
    tenses_list() Plain,
    tense_open(key: String, open: bool) Fallible,
    tense_check_start(key: String) Fallible,
    lessons_list() Plain,
    lesson_get(id: String) Fallible,
    lesson_start(id: String) Fallible,
    stories_list() Plain,
    story_get(id: String) Fallible,
    story_finish(id: String, correct: usize, duration_ms: i64) Fallible,
    missions_get() Plain,
    mission_pick(id: Option<String>) Fallible,
    missions_rest() Fallible,
    missions_places(off: Vec<String>) Fallible,
    mission_done(id: String, how: String) Fallible,
    said_note(id: i64, note: String) Fallible,
    said_remove(id: i64) Fallible,
    pieces_list() Plain,
    piece_save(id: Option<String>, title: String, lines: Vec<PieceLine>) Fallible,
    piece_delete(id: String) Fallible,
    piece_rehearsed(id: String, help: i64, duration_ms: i64) Fallible,
    piece_performed(id: String) Fallible,
    placement_status() Plain,
    placement_start() Plain,
    placement_submit(answers: Vec<PlacementAnswer>, again: bool) Fallible,
    word_search(query: String, limit: i64) Plain,
    phrase_search(query: String, limit: i64) Plain,
    word_detail(word_id: i64) Plain,
    word_mark_known(word_id: i64) Fallible,
    word_reset(word_id: i64) Fallible,
    own_list() Plain,
    own_lookup(text: String) Plain,
    own_add_word(word_id: i64, heard: Option<String>) Fallible,
    own_add_text(es: String, en: Option<String>) Fallible,
    own_edit_text(id: i64, es: String, en: Option<String>) Fallible,
    own_remove(id: i64) Fallible,
    topics_list() Plain,
    topics_choose(on: Vec<String>, share: TopicShare) Fallible,
    topic_get(key: String) Fallible,
    topic_set_word(key: String, word_id: i64, belongs: bool) Fallible,
    topic_create(name: String, icon: String) Fallible,
    topic_rename(key: String, name: String, icon: String) Fallible,
    topic_delete(key: String) Fallible,
    tts_speak(text: String) Plain,
    tts_info() Plain,
    hearing_wake() Plain,
    hearing_listen(text: String, recording: String) Plain,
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

/// Why a command can't be let through as it came, if it can't.
fn refuse(server: &Server, cmd: &str, args: &Value) -> Option<String> {
    match cmd {
        // The app itself takes an unknown session for a finished one and
        // ignores the answer without a word. Here it would go on for the rest
        // of a session that an update cut off.
        "round_submit" | "round_undo" | "session_finish" => (args["sessionId"].as_i64()? < server.first_session).then(|| {
            "Tilde se ha reiniciado y esta sesión se ha cortado. Lo que ya habías respondido está guardado; empieza otra sesión."
                .into()
        }),
        // On the desktop the path is the player's own; here it is anybody's
        // who can reach the port, so only what the screens list.
        "backup_restore" => match args["path"].as_str().and_then(|path| listed_backup(&server.app, Path::new(path))) {
            Some(_) => None,
            None => Some("No existe esa copia.".into()),
        },
        _ => None,
    }
}

/// `path`, if it is a file directly inside the backup folder.
fn listed_backup(app: &AppState, path: &Path) -> Option<PathBuf> {
    let folder = backup::folder(&app.app_dir).canonicalize().ok()?;
    let file = path.canonicalize().ok()?;
    (file.parent() == Some(folder.as_path()) && file.is_file()).then_some(file)
}

async fn command(
    State(server): State<Arc<Server>>,
    UrlPath(cmd): UrlPath<String>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    // Any web page can make a browser post a form or plain text here, with
    // the password it remembers. It can't send JSON without asking first,
    // and nothing here says yes to that.
    let json = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.split(';').next().unwrap_or_default().trim().eq_ignore_ascii_case("application/json"));
    if !json {
        return error(StatusCode::UNSUPPORTED_MEDIA_TYPE, "Content-Type: application/json");
    }
    // Only by name: a command would also take its arguments from a list, in
    // order, and `refuse` finds nothing in one.
    let args: serde_json::Map<String, Value> = if body.is_empty() {
        Default::default()
    } else {
        match serde_json::from_slice(&body) {
            Ok(v) => v,
            Err(e) => return error(StatusCode::BAD_REQUEST, format!("{cmd}: {e}")),
        }
    };
    let args = Value::Object(args);
    // Every command blocks (SQLite, speech, zip files): off the async threads.
    let answer = tokio::task::spawn_blocking(move || match refuse(&server, &cmd, &args) {
        Some(why) => Some(Err(why)),
        None => {
            let answer = dispatch(&server.app, &cmd, args);
            server.watch_backups();
            answer
        }
    })
    .await;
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
async fn backup_download(State(server): State<Arc<Server>>, Query(q): Query<DownloadQuery>) -> Response {
    let Some(file) = listed_backup(&server.app, Path::new(&q.path)) else {
        return error(StatusCode::NOT_FOUND, "No existe esa copia.");
    };
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "tilde-backup.zip".into());
    match tokio::fs::read(&file).await {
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

/// Whether the server and its progress database answer, and which version
/// this is. Outside the password: the container's health check asks.
async fn healthz(State(server): State<Arc<Server>>) -> Response {
    let version = server.version.clone();
    let well = tokio::task::spawn_blocking(move || {
        let user = server.app.user.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        tilde_app::db::schema_version(&user)
    })
    .await;
    match well {
        Ok(Ok(_)) => Json(serde_json::json!({ "ok": true, "version": version })).into_response(),
        _ => error(StatusCode::SERVICE_UNAVAILABLE, "The progress database does not answer."),
    }
}

// ---------------------------------------------------------------------------
// Screens
// ---------------------------------------------------------------------------

/// The built UI. Any address that isn't a file is a screen, which
/// `index.html` draws, except under `/_app/`: a piece of an older version
/// that a page still open asks for is gone, and has to say so. That is how
/// SvelteKit knows to load the new version.
fn screens(web_dir: &Path) -> Router {
    let pages = ServeDir::new(web_dir).fallback(ServeFile::new(web_dir.join("index.html")));
    Router::new().nest_service("/_app", ServeDir::new(web_dir.join("_app"))).fallback_service(pages)
}

/// What a phone asks for to install Tilde as an app: its name, colours and
/// icons, and nothing of the player's. Outside the password, because phones
/// ask for these files without it.
fn install_files(web_dir: &Path) -> Router {
    Router::new()
        .route_service("/manifest.webmanifest", ServeFile::new(web_dir.join("manifest.webmanifest")))
        .nest_service("/icons", ServeDir::new(web_dir.join("icons")))
}

/// What every answer says, whoever gives it.
///
/// Pieces with a hash in their name never change. Everything else is asked
/// for every time, or an update would leave browsers on an `index.html`
/// whose pieces are gone. Not `no-cache`: that asks by date, and going back
/// to an older version would answer "not modified".
///
/// And no page may show Tilde inside itself. The browser would log it in with
/// the password it remembers, and an invisible Tilde over that page's own
/// buttons would get the player's clicks: three of them delete everything.
/// (The second header is for browsers that don't know the first.)
async fn headers_for_all(uri: Uri, request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let there = response.status().is_success() || response.status() == StatusCode::NOT_MODIFIED;
    let forever = there && uri.path().starts_with("/_app/immutable/");
    let value = if forever { "max-age=31536000, immutable" } else { "no-store" };
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    headers.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("frame-ancestors 'none'"));
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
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

fn open_state(app_dir: &Path, content_db: &Path, phone: Option<&Ntfy>) -> AppState {
    let content = ContentDb::open(content_db)
        .unwrap_or_else(|e| fail(format!("Cannot open the word database at {}: {e}", content_db.display())));
    let opened = tilde_app::open_progress(app_dir).unwrap_or_else(|e| fail(format!("Cannot open the progress database: {e}")));
    if let Some(aside) = &opened.set_aside {
        eprintln!("{}", tilde_app::set_aside_message(aside, opened.recovered.as_ref()));
        if let Some(phone) = phone {
            let when = opened.recovered.as_ref().map(tilde_app::backup_time);
            phone.send_soon(ntfy::progress_damaged(when.as_deref()));
        }
    }
    let tts = tts::Tts::discover(app_dir);
    let mut app = AppState::new(content, opened.conn, tts, app_dir.to_path_buf());
    app.hearing = hearing::Hearing::discover(app_dir, std::env::current_exe().ok());
    app
}

fn router(server: Arc<Server>, web_dir: &Path, password: Option<String>) -> Router {
    let mut app = Router::new()
        .route("/api/backup_download", get(backup_download))
        .route("/api/{cmd}", post(command))
        // A restore carries a whole backup as JSON numbers.
        .layer(DefaultBodyLimit::max(256 * 1024 * 1024))
        .with_state(Arc::clone(&server))
        .merge(screens(web_dir));
    // whatever is merged after this needs no password
    if let Some(password) = password {
        app = app.layer(middleware::from_fn_with_state(Arc::new(password), require_password));
    }
    app.merge(install_files(web_dir))
        .merge(Router::new().route("/healthz", get(healthz)).with_state(server))
        .layer(middleware::from_fn(headers_for_all))
}

/// Asks the server at `addr` for `/healthz`, and gives what it says. The
/// image has no curl.
fn healthcheck(addr: &str) -> Result<String, String> {
    let limit = Duration::from_secs(4);
    let ask = |to: &std::net::SocketAddr| -> std::io::Result<String> {
        let mut stream = std::net::TcpStream::connect_timeout(to, limit)?;
        stream.set_read_timeout(Some(limit))?;
        stream.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer)?;
        Ok(answer)
    };
    // A name, as listening takes one too. It can stand for several addresses,
    // and the server is on the first that it could have.
    let mut answer = Err(format!("{addr}: no address"));
    for mut to in addr.to_socket_addrs().map_err(|e| format!("{addr}: {e}"))? {
        if to.ip().is_unspecified() {
            to.set_ip(if to.is_ipv4() { std::net::Ipv4Addr::LOCALHOST.into() } else { std::net::Ipv6Addr::LOCALHOST.into() });
        }
        answer = ask(&to).map_err(|e| format!("{to}: {e}"));
        if answer.is_ok() {
            break;
        }
    }
    let answer = answer?;
    match answer.split_whitespace().nth(1) {
        Some("200") => Ok(answer.lines().last().unwrap_or_default().to_owned()),
        _ => Err(answer),
    }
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
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        return println!("{}", healthcheck(&addr).unwrap_or_else(|e| fail(e)));
    }
    let phone = Ntfy::from_env();
    if std::env::args().nth(1).as_deref() == Some("test-message") {
        let phone = phone.unwrap_or_else(|| fail("TILDE_NTFY_URL, TILDE_NTFY_TOPIC and TILDE_NTFY_TOKEN aren't all set."));
        return phone.send(&ntfy::test()).unwrap_or_else(|e| fail(format!("ntfy didn't take it: {e}")));
    }
    if std::env::args().nth(1).as_deref() == Some("hear") {
        let dir = std::env::args_os().nth(2).unwrap_or_default();
        return hearing::serve(Path::new(&dir)).unwrap_or_else(|e| fail(e));
    }
    let app_dir = env_path("TILDE_DATA_DIR", "data");
    let content_db = env_path("TILDE_CONTENT_DB", "resources/content.db");
    let web_dir = env_path("TILDE_WEB_DIR", "build");
    let password = std::env::var("TILDE_PASSWORD").ok().filter(|p| !p.is_empty());
    let version = std::env::var("TILDE_VERSION").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "dev".into());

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

    let app = open_state(&app_dir, &content_db, phone.as_ref());
    let server = Arc::new(Server::new(app, version, phone));
    server.app.warm_up();
    {
        // What a killed run left half-written, as the desktop app does.
        let app_dir = app_dir.clone();
        std::thread::spawn(move || {
            if let Some(hour_ago) = SystemTime::now().checked_sub(Duration::from_secs(3600)) {
                backup::sweep_stale(&app_dir, &tts::cache_dir(&app_dir), &backup::folder(&app_dir), hour_ago);
            }
        });
    }

    if password.is_none() {
        eprintln!("TILDE_PASSWORD is not set: anyone who can reach {addr} can use this Tilde.");
    }
    let version = server.version.clone();
    let app = router(server, &web_dir, password);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| fail(format!("Cannot listen on {addr}: {e}")));
    eprintln!("Tilde {version} is on http://{addr} (data in {})", app_dir.display());
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
        .unwrap_or_else(|e| fail(e));
}

#[cfg(test)]
mod tests;
