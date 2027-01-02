//! The server's own part, asked over HTTP: what it lets through, what it
//! serves and with which headers. The commands are tested in tilde-app.

use super::*;
use axum::http::Request as HttpRequest;
use http_body_util::BodyExt;
use std::future::IntoFuture;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use tilde_core::types::Notice;
use tower::ServiceExt;

/// A data directory, a built UI with one piece in it, and a server on them.
struct Site {
    dir: PathBuf,
    server: Arc<Server>,
    app: Router,
}

const CONTENT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db");

fn site(password: Option<&str>) -> Site {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tilde_server_test_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("web/_app/immutable")).unwrap();
    std::fs::write(dir.join("web/index.html"), "the screens").unwrap();
    std::fs::write(dir.join("web/_app/version.json"), "{}").unwrap();
    std::fs::write(dir.join("web/_app/immutable/app.abc.js"), "a piece").unwrap();
    std::fs::create_dir_all(dir.join("web/icons")).unwrap();
    std::fs::write(dir.join("web/icons/192.png"), "an icon").unwrap();
    std::fs::write(dir.join("web/manifest.webmanifest"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    started(dir, password)
}

/// A server over what there is in that directory: at first nothing.
fn started(dir: PathBuf, password: Option<&str>) -> Site {
    let server = Arc::new(Server::new(open_state(&dir.join("data"), Path::new(CONTENT)), "abc123".into()));
    let app = router(Arc::clone(&server), &dir.join("web"), password.map(str::to_owned));
    Site { dir, server, app }
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: String,
}

impl Answer {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("{e}: {}", self.body))
    }

    fn cache(&self) -> &str {
        self.headers[header::CACHE_CONTROL].to_str().unwrap()
    }
}

impl Site {
    async fn ask(&self, request: HttpRequest<Body>) -> Answer {
        let response = self.app.clone().oneshot(request).await.unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let body = response.into_body().collect().await.unwrap().to_bytes();
        Answer { status, headers, body: String::from_utf8_lossy(&body).into_owned() }
    }

    async fn get(&self, path: &str) -> Answer {
        self.ask(HttpRequest::get(path).body(Body::empty()).unwrap()).await
    }

    async fn call(&self, cmd: &str, args: Value) -> Answer {
        let request = HttpRequest::post(format!("/api/{cmd}")).header(header::CONTENT_TYPE, "application/json");
        self.ask(request.body(Body::from(args.to_string())).unwrap()).await
    }

    /// The same, under a name.
    async fn call_as(&self, name: &str, cmd: &str, args: Value) -> Answer {
        let request = HttpRequest::post(format!("/api/{cmd}")).header(header::CONTENT_TYPE, "application/json").header(ONCE, name);
        self.ask(request.body(Body::from(args.to_string())).unwrap()).await
    }
}

#[test]
fn every_command_the_screens_call_is_answered() {
    let site = site(None);
    let server = &site.server;
    let api = include_str!("../../../src/lib/api.ts");
    let called: std::collections::BTreeSet<&str> = api
        .split("return invoke<")
        .skip(1)
        .filter_map(|call| call.split_once(">(\"")?.1.split('"').next())
        .collect();
    assert!(called.len() >= 27, "{called:?}");
    // no arguments at all: none of them runs, but the ones there are object
    let missing: Vec<_> = called.into_iter().filter(|cmd| dispatch(&server.app, cmd, Value::Null).is_none()).collect();
    assert_eq!(missing, ["backup_folder_set"], "only the folder picker is left out");
}

#[tokio::test]
async fn commands_answer_as_they_do_on_the_desktop() {
    let site = site(None);
    let hits = site.call("word_search", serde_json::json!({ "query": "hablar", "limit": 1 })).await;
    assert_eq!((hits.status, hits.json()[0]["lemma"].as_str()), (StatusCode::OK, Some("hablar")));
    // a command's own error is its message, as a string
    let bad = site.call("backup_import", serde_json::json!({ "data": "AQID" })).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.json().is_string());
    assert_eq!(site.call("no_such_command", serde_json::json!({})).await.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn arguments_come_by_name_and_no_deeper_than_they_can_be_read() {
    let site = site(None);
    // a list would be taken in order, past what `refuse` looks at
    for body in [serde_json::json!([]), serde_json::json!(["hablar", 1]), "hablar".into(), Value::Null] {
        assert_eq!(site.call("word_search", body.clone()).await.status, StatusCode::BAD_REQUEST, "{body}");
    }
    // RUSTSEC-2026-0650: serde_json before 1.0.157 follows this one until the
    // stack is full, which ends the whole server (and this test with it)
    let mut nested = "1".to_string();
    for _ in 0..400 {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120)).replace('\\', "\\u005c").replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    for body in [format!(r#"{{"query":{nested},"limit":1}}"#), nested] {
        let request = HttpRequest::post("/api/word_search").header(header::CONTENT_TYPE, "application/json");
        let answer = site.ask(request.body(Body::from(body)).unwrap()).await;
        assert!(answer.status.is_client_error(), "{}", answer.status);
    }
}

#[tokio::test]
async fn another_web_page_cannot_give_commands() {
    let site = site(None);
    // what a page elsewhere can have a browser send without asking: a form or
    // plain text, or nothing
    for kind in [Some("text/plain"), Some("application/x-www-form-urlencoded"), None] {
        let mut request = HttpRequest::post("/api/progress_reset");
        if let Some(kind) = kind {
            request = request.header(header::CONTENT_TYPE, kind);
        }
        let answer = site.ask(request.body(Body::from("{}")).unwrap()).await;
        assert_eq!(answer.status, StatusCode::UNSUPPORTED_MEDIA_TYPE, "{kind:?}");
    }
    // JSON it has to ask about first, and it isn't told yes
    let ask = HttpRequest::options("/api/progress_reset").header(header::ORIGIN, "https://elsewhere.example");
    let answer = site.ask(ask.body(Body::empty()).unwrap()).await;
    assert!(!answer.headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
}

#[tokio::test]
async fn no_page_can_show_tilde_inside_itself() {
    for password in [None, Some("sésamo")] {
        let site = site(password);
        // each kind of answer, those without the password and the errors too
        for path in [
            "/",
            "/settings",
            "/_app/version.json",
            "/_app/immutable/app.abc.js",
            "/_app/gone.js",
            "/api/backup_download?path=x",
            "/healthz",
            "/manifest.webmanifest",
            "/icons/192.png",
            "/icons/gone.png",
        ] {
            let answer = site.get(path).await;
            assert_eq!(answer.headers[header::CONTENT_SECURITY_POLICY], "frame-ancestors 'none'", "{path}: {}", answer.status);
            assert_eq!(answer.headers[header::X_FRAME_OPTIONS], "DENY", "{path}: {}", answer.status);
        }
    }
}

#[tokio::test]
async fn the_password_covers_all_but_the_health_check_and_what_installs_the_app() {
    let site = site(Some("ábrete: sésamo"));
    let with = |path: &str, pair: &str| {
        let basic = base64::engine::general_purpose::STANDARD.encode(pair);
        HttpRequest::get(path).header(header::AUTHORIZATION, format!("Basic {basic}")).body(Body::empty()).unwrap()
    };
    for path in ["/", "/settings", "/_app/version.json", "/_app/gone.js", "/api/backup_download?path=x"] {
        let answer = site.get(path).await;
        assert_eq!(answer.status, StatusCode::UNAUTHORIZED, "{path}");
        assert!(answer.headers.contains_key(header::WWW_AUTHENTICATE));
    }
    assert_eq!(site.call("profile_get", serde_json::json!({})).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(site.ask(with("/", "me:wrong")).await.status, StatusCode::UNAUTHORIZED);
    // any user name, and a password with a colon in it
    assert_eq!(site.ask(with("/", "me:ábrete: sésamo")).await.status, StatusCode::OK);
    let health = site.get("/healthz").await;
    assert_eq!((health.status, health.json()["version"].as_str()), (StatusCode::OK, Some("abc123")));
    // a phone fetches these without the password, with the type it goes by
    for (path, kind) in [("/manifest.webmanifest", "application/manifest+json"), ("/icons/192.png", "image/png")] {
        let answer = site.get(path).await;
        assert_eq!((answer.status, answer.cache()), (StatusCode::OK, "no-store"), "{path}");
        assert_eq!(answer.headers[header::CONTENT_TYPE], kind, "{path}");
    }
    // and there is no way from there to anything else
    for path in ["/icons", "/icons/", "/icons/gone.png", "/icons/../index.html", "/icons/%2e%2e/index.html", "/icons/..%2findex.html"] {
        let answer = site.get(path).await;
        assert!(!answer.status.is_success() && !answer.body.contains("the screens"), "{path}: {}", answer.status);
    }
}

#[tokio::test]
async fn an_update_reaches_browsers() {
    let site = site(None);
    // every screen's address is index.html, never kept
    for path in ["/", "/settings", "/index.html", "/_app/version.json"] {
        let answer = site.get(path).await;
        assert_eq!((answer.status, answer.cache()), (StatusCode::OK, "no-store"), "{path}");
    }
    assert_eq!(site.get("/settings").await.body, "the screens");
    // pieces are kept for good
    let piece = site.get("/_app/immutable/app.abc.js").await;
    assert_eq!((piece.body.as_str(), piece.cache()), ("a piece", "max-age=31536000, immutable"));
    // also when a browser asks whether the one it has is still good
    let again = HttpRequest::get("/_app/immutable/app.abc.js").header(header::IF_MODIFIED_SINCE, &piece.headers[header::LAST_MODIFIED]);
    let same = site.ask(again.body(Body::empty()).unwrap()).await;
    assert_eq!((same.status, same.cache()), (StatusCode::NOT_MODIFIED, "max-age=31536000, immutable"));
    // and a piece of an older version is gone, not index.html, nor remembered as gone
    let gone = site.get("/_app/immutable/app.old.js").await;
    assert_eq!((gone.status, gone.cache()), (StatusCode::NOT_FOUND, "no-store"));
}

#[tokio::test]
async fn a_session_cut_off_by_a_restart_says_so() {
    let before = site(None);
    let result = serde_json::json!({ "roundIndex": 0, "correct": true, "durationMs": 900, "quality": null, "missedWordIds": [] });
    let start = before.call("session_start", serde_json::json!({ "kind": "quick" })).await.json();
    let submit = serde_json::json!({ "sessionId": start["sessionId"], "roundId": start["rounds"][0]["id"], "result": result });
    assert_eq!(before.call("round_submit", submit.clone()).await.status, StatusCode::OK);
    before.server.app.close();

    let after = started(before.dir.clone(), None);
    // so that a number given out again would be found
    after.call("session_start", serde_json::json!({ "kind": "quick" })).await;
    for cmd in ["round_submit", "round_undo", "session_finish"] {
        let old = after.call(cmd, submit.clone()).await;
        assert_eq!(old.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(old.body.contains("Tilde se ha reiniciado"), "{cmd}: {}", old.body);
    }
    // what was answered before it is there, backed up, and counted once
    let profile = after.call("profile_get", serde_json::json!({})).await.json();
    assert_eq!(profile["sessionsTotal"], 1);
    let folder = after.call("backup_folder", serde_json::json!({})).await.json();
    assert_eq!(folder["backups"][0]["kind"], "auto");
}

/// A story read on a train: the answer to "I've read it" never arrives, and
/// the page asks again. Or the first is still being worked on.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_asked_twice_under_one_name_is_done_once() {
    let site = site(None);
    let id = site.call("stories_list", serde_json::json!({})).await.json()[0]["id"].clone();
    let read = serde_json::json!({ "id": id, "correct": 1, "durationMs": 60_000 });
    let times = async || site.call("profile_get", serde_json::json!({})).await.json()["xp"].as_i64().unwrap();
    let (one, two) = tokio::join!(
        site.call_as("a", "story_finish", read.clone()),
        site.call_as("a", "story_finish", read.clone()),
    );
    assert_eq!((one.status, &one.body), (StatusCode::OK, &two.body));
    let xp = times().await;
    assert_eq!(xp, one.json()["xp"].as_i64().unwrap(), "it was counted twice");
    // read again another day, it counts again; and so it does for a page
    // from before there were names
    site.call_as("b", "story_finish", read.clone()).await;
    site.call("story_finish", read).await;
    assert_eq!(times().await, 3 * xp);
    // a name is one question's: another that has the same is asked all the same
    assert_eq!(site.call_as("a", "notice_seen", serde_json::json!({})).await.body, "null");
    // not for what is only looked up, which would go stale
    site.call_as("c", "profile_get", serde_json::json!({})).await;
    assert!(locked(&site.server.answered.0).iter().all(|(name, _)| !name.contains("profile_get")));
    for n in 0..100 {
        site.call_as(&format!("n{n}"), "notice_seen", serde_json::json!({})).await;
    }
    assert_eq!(locked(&site.server.answered.0).len(), Answered::MANY);
}

/// A restore that takes a minute is no reason to take the server down.
#[tokio::test]
async fn a_server_that_is_busy_is_well_and_one_that_cannot_save_is_not() {
    let site = site(None);
    // something that has the progress to itself until it is told to stop
    let (stop, stopped) = mpsc::channel::<()>();
    let (started, has_it) = mpsc::channel();
    let server = Arc::clone(&site.server);
    let busy = std::thread::spawn(move || {
        let _progress = server.app.user.lock().unwrap();
        started.send(()).unwrap();
        let _ = stopped.recv();
    });
    has_it.recv().unwrap();
    assert_eq!(site.get("/healthz").await.status, StatusCode::OK);
    // but not for ever
    *site.server.busy.lock().unwrap() = Instant::now().checked_sub(Duration::from_secs(301));
    assert_eq!(site.get("/healthz").await.status, StatusCode::SERVICE_UNAVAILABLE);
    drop(stop);
    busy.join().unwrap();

    assert_eq!(site.get("/healthz").await.status, StatusCode::OK);
    assert!(site.server.busy.lock().unwrap().is_none());
    site.server.app.user.lock().unwrap().execute_batch("ALTER TABLE cards RENAME TO lost").unwrap();
    assert_eq!(site.get("/healthz").await.status, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn only_backups_in_the_folder_can_be_fetched_or_restored() {
    let site = site(None);
    let path = site.call("backup_export", serde_json::json!({})).await.json().as_str().unwrap().to_owned();
    let got = site.get(&format!("/api/backup_download?path={path}")).await;
    assert_eq!(got.status, StatusCode::OK);
    assert!(got.headers[header::CONTENT_DISPOSITION].to_str().unwrap().contains(".zip"));
    assert_eq!(site.call("backup_restore", serde_json::json!({ "path": path })).await.status, StatusCode::OK);

    // the same backup, but outside the folder, and ways out of it
    let outside = site.dir.join("elsewhere.zip");
    std::fs::copy(&path, &outside).unwrap();
    let folder = Path::new(&path).parent().unwrap();
    std::fs::write(folder.join("notes.txt"), "not a backup").unwrap();
    for path in [
        outside.clone(),
        folder.join("../../elsewhere.zip"),
        folder.join("../tilde_user.db"),
        folder.join("notes.txt"),
        folder.to_path_buf(),
        folder.join("missing.zip"),
    ] {
        let path = path.to_str().unwrap();
        assert_eq!(site.get(&format!("/api/backup_download?path={path}")).await.status, StatusCode::NOT_FOUND, "{path}");
        let restored = site.call("backup_restore", serde_json::json!({ "path": path })).await;
        assert_eq!(restored.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
        // nor by leaving out what the path is called
        assert_eq!(site.call("backup_restore", serde_json::json!([path])).await.status, StatusCode::BAD_REQUEST, "{path}");
    }
    for args in [serde_json::json!({}), serde_json::json!({ "path": null }), serde_json::json!({ "path": [path] })] {
        let restored = site.call("backup_restore", args).await;
        assert_eq!((restored.status, restored.json().as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("No existe esa copia.")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_health_check_finds_the_server_where_it_listens() {
    let site = site(None);
    // whatever listening takes: a number, any address, and a name
    for host in ["127.0.0.1", "0.0.0.0", "localhost"] {
        let listener = tokio::net::TcpListener::bind((host, 0)).await.unwrap();
        let addr = format!("{host}:{}", listener.local_addr().unwrap().port());
        let server = tokio::spawn(axum::serve(listener, site.app.clone()).into_future());
        let asked = addr.clone();
        let answer = tokio::task::spawn_blocking(move || healthcheck(&asked)).await.unwrap();
        assert!(answer.as_ref().is_ok_and(|a| a.contains("abc123")), "{addr}: {answer:?}");
        server.abort();
        let _ = server.await;
        assert!(tokio::task::spawn_blocking(move || healthcheck(&addr)).await.unwrap().is_err(), "nobody is there any more");
    }
}

// ---------------------------------------------------------------------------
// Messages to the player's phone
// ---------------------------------------------------------------------------

/// Something in ntfy's place. It answers with `status`, or takes what comes
/// and never answers, and hands on the token and the message of each request.
fn stand_in(status: Option<u16>) -> (Ntfy, mpsc::Receiver<(String, Value)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let (sent, received) = mpsc::channel();
    std::thread::spawn(move || {
        let mut open = Vec::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut lines = Vec::new();
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line.trim().is_empty() {
                    break;
                }
                lines.push(line.trim().to_owned());
            }
            assert_eq!(lines[0], "POST / HTTP/1.1");
            let value = |name: &str| {
                let of = |line: &String| line.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.to_owned());
                lines.iter().find_map(of).unwrap_or_else(|| panic!("no {name} in {lines:?}"))
            };
            let mut body = vec![0; value("content-length").parse().unwrap()];
            reader.read_exact(&mut body).unwrap();
            // before the answer: after it, Tilde may look for the message here first
            let wanted = sent.send((value("authorization"), serde_json::from_slice(&body).unwrap())).is_ok();
            if let Some(status) = status {
                write!(stream, "HTTP/1.1 {status} So\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            }
            open.push(stream);
            if !wanted {
                return;
            }
        }
    });
    let phone = Ntfy::from_settings(|name| {
        Some(match name {
            "TILDE_NTFY_URL" => url.clone(),
            "TILDE_NTFY_TOPIC" => "tilde".into(),
            _ => "tk_test".into(),
        })
    });
    (phone.unwrap(), received)
}

const SOON: Duration = Duration::from_secs(5);

#[test]
fn nothing_is_sent_unless_all_three_settings_are_there() {
    let all = ["TILDE_NTFY_URL", "TILDE_NTFY_TOPIC", "TILDE_NTFY_TOKEN"];
    let but = |missing: &str, value: Option<&str>| {
        Ntfy::from_settings(|name| if name == missing { value.map(str::to_owned) } else { all.contains(&name).then(|| "http://x".into()) })
    };
    assert!(but("", None).is_some());
    for name in all {
        assert!(but(name, None).is_none(), "{name}");
        assert!(but(name, Some("")).is_none(), "{name}");
    }
}

#[test]
fn a_message_that_ntfy_refuses_says_why() {
    let (phone, received) = stand_in(Some(403));
    assert!(phone.send(&ntfy::test()).unwrap_err().contains("403"));
    let (token, message) = received.recv_timeout(SOON).unwrap();
    assert_eq!(token, "Bearer tk_test");
    assert_eq!((&message["topic"], &message["priority"]), (&"tilde".into(), &3.into()));
    assert_eq!(message["title"], "Tilde llega a tu móvil");
}

/// One look at what there is to say, without the pause after a failure.
fn look(messages: &mut Messages, app: &AppState) {
    messages.next = Instant::now();
    messages.look(app);
}

#[tokio::test]
async fn damaged_progress_is_told_to_the_phone_until_it_arrives() {
    let first = site(None);
    let data = first.dir.join("data");
    first.call("backup_export", serde_json::json!({})).await;
    let damage = |backups: bool| {
        if !backups {
            std::fs::remove_dir_all(data.join("backups")).unwrap();
        }
        for file in ["tilde_user.db-wal", "tilde_user.db-shm"] {
            let _ = std::fs::remove_file(data.join(file));
        }
        std::fs::write(data.join("tilde_user.db"), "not a database at all").unwrap();
        let state = open_state(&data, Path::new(CONTENT));
        // ntfy isn't up yet, and then Tilde is started again
        let (down, refused) = stand_in(Some(502));
        let mut messages = Messages::new(down);
        look(&mut messages, &state);
        look(&mut messages, &state);
        assert_eq!(refused.try_iter().count(), 2);
        drop(state);
        let state = open_state(&data, Path::new(CONTENT));
        let (phone, received) = stand_in(Some(200));
        let mut messages = Messages::new(phone);
        look(&mut messages, &state);
        let message = received.recv_timeout(SOON).unwrap().1;
        assert_eq!(message["title"], "Tu progreso estaba dañado");
        // once it has arrived it is not said again, nor at the next start
        look(&mut messages, &state);
        look(&mut messages, &open_state(&data, Path::new(CONTENT)));
        assert!(received.try_recv().is_err());
        // and the screens say it too, until it has been read there
        assert_eq!(tilde_app::notice_get(&state).unwrap().what, "damaged");
        message["message"].as_str().unwrap().to_owned()
    };
    let recovered = damage(true);
    assert!(recovered.contains("Hemos recuperado tu copia de seguridad del ") && recovered.contains("put back your backup"), "{recovered}");
    let fresh = damage(false);
    assert!(fresh.contains("Empiezas con un progreso nuevo") && fresh.contains("a fresh one"), "{fresh}");
}

#[test]
fn a_message_says_what_happened_and_what_can_be_done() {
    let told = |what: &str, recovered: Option<i64>, others: bool| {
        let message = ntfy::progress_replaced(&Notice { what: what.into(), at: 0, aside: None, recovered, others });
        (message.title, format!("{} {}", message.spanish, message.english))
    };
    let (title, text) = told("missing", Some(1_767_355_200), true);
    assert!(!title.contains("dañado") && text.contains("2026") && !text.contains("deleted"), "{title}: {text}");
    // the second of January and the first of February look alike in numbers
    assert!(text.contains(" January 2026"), "{text}");
    // nobody is sent to choose from a list with nothing in it
    assert!(told("damaged", None, true).1.contains("Ajustes"));
    assert!(!told("damaged", None, false).1.contains("Ajustes"));
}

#[test]
fn a_message_that_does_not_arrive_waits_longer_each_time() {
    let site = site(None);
    std::fs::write(site.dir.join("data/notice.json"), r#"{"what":"missing","at":1,"aside":null,"recovered":1,"others":true,"done":true}"#).unwrap();
    let (down, refused) = stand_in(Some(502));
    let mut messages = Messages::new(down);
    let mut pauses = Vec::new();
    for _ in 0..12 {
        pauses.push(messages.pause);
        look(&mut messages, &site.server.app);
        // too soon, so nothing is sent
        messages.look(&site.server.app);
    }
    assert_eq!(refused.try_iter().count(), 12);
    assert!(pauses.windows(2).all(|p| p[0] < p[1] || p[1] == Messages::LONGEST_PAUSE), "{pauses:?}");
    assert_eq!(pauses[11], Messages::LONGEST_PAUSE);
}

/// Plays a session of one answer to its end.
async fn play(site: &Site) -> Answer {
    let start = site.call("session_start", serde_json::json!({ "kind": "quick" })).await.json();
    let id = start["sessionId"].as_i64().unwrap();
    let result = serde_json::json!({ "roundIndex": 0, "correct": true, "durationMs": 900, "quality": null, "missedWordIds": [] });
    let submit = serde_json::json!({ "sessionId": id, "roundId": start["rounds"][0]["id"], "result": result });
    assert_eq!(site.call("round_submit", submit).await.status, StatusCode::OK);
    site.call("session_finish", serde_json::json!({ "sessionId": id })).await
}

#[tokio::test]
async fn a_failing_backup_is_told_once_it_arrives_and_only_once() {
    let site = site(None);
    let state = &site.server.app;
    let played = async || {
        assert_eq!(play(&site).await.status, StatusCode::OK);
        state.keeper.wait(SOON);
    };
    let (phone, received) = stand_in(Some(200));
    let (down, refused) = stand_in(Some(502));
    let mut messages = Messages::new(phone.clone());
    let backups = site.dir.join("data/backups");
    played().await;
    look(&mut messages, state);
    assert!(received.try_recv().is_err());

    for _ in 0..2 {
        let _ = std::fs::remove_dir_all(&backups);
        std::fs::write(&backups, "not a folder").unwrap();
        played().await;
        messages.phone = down.clone();
        look(&mut messages, state);
        assert_eq!(refused.try_iter().count(), 1);
        messages.phone = phone.clone();
        look(&mut messages, state);
        let message = received.recv_timeout(SOON).unwrap().1;
        assert_eq!(message["title"], "Tu copia de seguridad ha fallado");
        assert!(message["message"].as_str().unwrap().contains("No se pudo crear la carpeta de copias"), "{message}");
        // it is still failing, which is no news
        played().await;
        look(&mut messages, state);
        assert!(received.try_recv().is_err());

        std::fs::remove_file(&backups).unwrap();
        played().await;
        look(&mut messages, state);
        assert!(received.try_recv().is_err());
    }
}
