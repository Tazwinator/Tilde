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
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};
use tilde_app::content::ContentDb;
use tilde_app::{backup, hearing, recovery, tts, AppState};
use tilde_core::types::{PieceLine, PlacementAnswer, RoundResult, SessionKind, Settings, TopicShare, UndoReason};
use tower_http::services::{ServeDir, ServeFile};

/// What the request handlers share.
struct Server {
    app: AppState,
    version: String,
    answered: Answered,
    /// Since when the health check has found the progress in use, each time
    /// it looked.
    busy: Mutex<Option<Instant>>,
}

impl Server {
    fn new(app: AppState, version: String) -> Server {
        Server { app, version, answered: Answered::default(), busy: Mutex::new(None) }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The last answers given, each under the name the page gave its question.
///
/// A page that hears nothing back can't know whether the question or the
/// answer was lost. When it asks again, it does so under the same name, and
/// what it asked for isn't done twice: a story read once isn't counted twice.
#[derive(Default)]
struct Answered(Mutex<VecDeque<(String, Arc<OnceLock<Outcome>>)>>);

/// What a command gave; nothing if there is no such command.
type Outcome = Option<Result<Value, String>>;

impl Answered {
    /// One player doesn't get far while an answer is on its way.
    const MANY: usize = 32;

    /// Does `work` unless it was done under that name. If it is being done
    /// at this moment, waits for that.
    fn once(&self, name: Option<String>, work: impl FnOnce() -> Outcome) -> Outcome {
        let Some(name) = name else {
            return work();
        };
        let answer = {
            let mut known = locked(&self.0);
            match known.iter().find(|(known, _)| *known == name) {
                Some((_, answer)) => Arc::clone(answer),
                None => {
                    let answer = Arc::<OnceLock<Outcome>>::default();
                    known.push_back((name, Arc::clone(&answer)));
                    if known.len() > Self::MANY {
                        known.pop_front();
                    }
                    answer
                }
            }
        };
        answer.get_or_init(work).clone()
    }
}

/// The header with the name of a question.
const ONCE: &str = "idempotency-key";

/// What the player's phone still has to be told, and when to try again: it
/// goes wrong when the power has been gone, and then the network or ntfy may
/// take longer to come back than Tilde does.
struct Messages {
    phone: Ntfy,
    /// The automatic backups have stopped working, and the phone knows. Said
    /// once, and not again until one has worked.
    backup_failing: bool,
    next: Instant,
    pause: Duration,
}

impl Messages {
    const LOOK_EVERY: Duration = Duration::from_secs(5);
    const LONGEST_PAUSE: Duration = Duration::from_secs(3600);

    fn new(phone: Ntfy) -> Messages {
        Messages { phone, backup_failing: false, next: Instant::now(), pause: Self::LOOK_EVERY }
    }

    /// Sends what there is to say. If it isn't taken, waits twice as long
    /// before the next try each time.
    fn look(&mut self, app: &AppState) {
        if Instant::now() < self.next {
            return;
        }
        match self.tell(app) {
            Ok(()) => self.pause = Self::LOOK_EVERY,
            Err(e) => {
                eprintln!("A message didn't reach ntfy: {e}");
                self.next = Instant::now() + self.pause;
                self.pause = (self.pause * 2).min(Self::LONGEST_PAUSE);
            }
        }
    }

    fn tell(&mut self, app: &AppState) -> Result<(), String> {
        if let Some(notice) = recovery::to_phone(&app.app_dir) {
            self.phone.send(&ntfy::progress_replaced(&notice))?;
            recovery::phoned(&app.app_dir);
        }
        // one that went into Tilde's own folder is a backup all the same
        let problem = app.keeper.problem().filter(|problem| !problem.elsewhere);
        if let (Some(problem), false) = (&problem, self.backup_failing) {
            self.phone.send(&ntfy::backup_failed(&problem.message))?;
        }
        self.backup_failing = problem.is_some();
        Ok(())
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
        /// The ones that can fail are the ones that save something: see
        /// `Answered`. What the others give is asked for anew, and may be big.
        fn saves(cmd: &str) -> bool {
            $( (cmd == stringify!($name) && stringify!($wrap) == "Fallible") )||*
        }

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
    session_finish(session_id: i64) Fallible,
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
    backup_import(data: String) Fallible,
    backup_restore(path: String) Fallible,
    progress_reset() Fallible,
    notice_get() Plain,
    notice_seen() Fallible,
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
        // On the desktop the path is the player's own; here it is anybody's
        // who can reach the port, so only what the screens list.
        "backup_restore" => match args["path"].as_str().and_then(|path| backup::listed(&server.app.app_dir, Path::new(path))) {
            Some(_) => None,
            None => Some("No existe esa copia.".into()),
        },
        _ => None,
    }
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
    let name = headers.get(ONCE).and_then(|v| v.to_str().ok()).filter(|_| saves(&cmd)).map(|name| format!("{cmd} {name}"));
    // Every command blocks (SQLite, speech, zip files): off the async threads.
    let answer = tokio::task::spawn_blocking(move || match refuse(&server, &cmd, &args) {
        Some(why) => Some(Err(why)),
        None => server.answered.once(name, || dispatch(&server.app, &cmd, args)),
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

/// A backup as a download: what "show in folder" is on the desktop. Only those
/// that Settings lists.
async fn backup_download(State(server): State<Arc<Server>>, Query(q): Query<DownloadQuery>) -> Response {
    let Some(file) = backup::listed(&server.app.app_dir, Path::new(&q.path)) else {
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
        // A restore or a big import has the progress to itself for a while,
        // and that is no illness: to take the server down then is. It is one
        // if it goes on and on.
        const LONG: Duration = Duration::from_secs(300);
        let user = match server.app.user.try_lock() {
            Ok(user) => user,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => return locked(&server.busy).get_or_insert_with(Instant::now).elapsed() < LONG,
        };
        *locked(&server.busy) = None;
        tilde_app::db::works(&user).map_err(|e| eprintln!("The progress database doesn't work: {e}")).is_ok()
    })
    .await;
    match well {
        Ok(true) => Json(serde_json::json!({ "ok": true, "version": version })).into_response(),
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

fn open_state(app_dir: &Path, content_db: &Path) -> AppState {
    let content = ContentDb::open(content_db)
        .unwrap_or_else(|e| fail(format!("Cannot open the word database at {}: {e}", content_db.display())));
    let progress = tilde_app::open_progress(app_dir).unwrap_or_else(|e| fail(format!("Cannot open the progress database: {e}")));
    if let Some(notice) = recovery::notice(app_dir) {
        eprintln!("{}", ntfy::progress_replaced(&notice).english);
        if let Some(aside) = notice.aside {
            eprintln!("The damaged file is {aside}.");
        }
    }
    let tts = tts::Tts::discover(app_dir);
    let mut app = AppState::new(content, progress, tts, app_dir.to_path_buf());
    app.hearing = hearing::Hearing::discover(app_dir, std::env::current_exe().ok());
    app
}

fn router(server: Arc<Server>, web_dir: &Path, password: Option<String>) -> Router {
    let mut app = Router::new()
        .route("/api/backup_download", get(backup_download))
        .route("/api/{cmd}", post(command))
        // A restore carries a whole backup.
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

    let server = Arc::new(Server::new(open_state(&app_dir, &content_db), version));
    server.app.warm_up();
    {
        let server = Arc::clone(&server);
        std::thread::spawn(move || server.app.tidy_up());
    }
    if let Some(phone) = phone {
        let server = Arc::clone(&server);
        let mut messages = Messages::new(phone);
        std::thread::spawn(move || loop {
            messages.look(&server.app);
            std::thread::sleep(Messages::LOOK_EVERY);
        });
    }

    if password.is_none() {
        eprintln!("TILDE_PASSWORD is not set: anyone who can reach {addr} can use this Tilde.");
    }
    let version = server.version.clone();
    let app = router(Arc::clone(&server), &web_dir, password);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .unwrap_or_else(|e| fail(format!("Cannot listen on {addr}: {e}")));
    eprintln!("Tilde {version} is on http://{addr} (data in {})", app_dir.display());
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown())
        .await
        .unwrap_or_else(|e| fail(e));
    server.app.close();
}

#[cfg(test)]
mod tests;
