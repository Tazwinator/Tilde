//! The server's own part, asked over HTTP: what it lets through, what it
//! serves and with which headers. The commands are tested in tilde-app.

use super::*;
use axum::http::Request as HttpRequest;
use http_body_util::BodyExt;
use std::sync::atomic::AtomicUsize;
use tower::ServiceExt;

/// A data directory, a built UI with one piece in it, and a server on them.
struct Site {
    dir: PathBuf,
    app: Router,
}

fn site(password: Option<&str>) -> Site {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tilde_server_test_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("web/_app/immutable")).unwrap();
    std::fs::write(dir.join("web/index.html"), "the screens").unwrap();
    std::fs::write(dir.join("web/_app/version.json"), "{}").unwrap();
    std::fs::write(dir.join("web/_app/immutable/app.abc.js"), "a piece").unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let content = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"));
    let server = Server::new(open_state(&dir.join("data"), content), "abc123".into());
    let app = router(Arc::new(server), &dir.join("web"), password.map(str::to_owned));
    Site { dir, app }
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
}

#[test]
fn every_command_the_screens_call_is_answered() {
    let site = site(None);
    let server = Server::new(
        open_state(
            &site.dir.join("data"),
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db")),
        ),
        String::new(),
    );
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
    let bad = site.call("backup_import", serde_json::json!({ "bytes": [1, 2, 3] })).await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(bad.json().is_string());
    assert_eq!(site.call("no_such_command", Value::Null).await.status, StatusCode::NOT_FOUND);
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
async fn the_password_covers_everything_but_the_health_check() {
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
    // and a piece of an older version is gone, not index.html, nor remembered as gone
    let gone = site.get("/_app/immutable/app.old.js").await;
    assert_eq!((gone.status, gone.cache()), (StatusCode::NOT_FOUND, "no-store"));
}

#[tokio::test]
async fn a_session_cut_off_by_a_restart_says_so() {
    let site = site(None);
    let result = serde_json::json!({ "roundIndex": 0, "correct": true, "durationMs": 900, "quality": null, "missedWordIds": [] });
    let start = site.call("session_start", serde_json::json!({ "kind": "quick" })).await.json();
    let submit = |session: i64| serde_json::json!({ "sessionId": session, "roundId": start["rounds"][0]["id"], "result": result });
    let id = start["sessionId"].as_i64().unwrap();
    assert_eq!(site.call("round_submit", submit(id)).await.status, StatusCode::OK);
    for args in [submit(id - 1), submit(1)] {
        for cmd in ["round_submit", "round_undo"] {
            let old = site.call(cmd, args.clone()).await;
            assert_eq!(old.status, StatusCode::UNPROCESSABLE_ENTITY);
            assert!(old.body.contains("se ha reiniciado"), "{}", old.body);
        }
    }
    let finish = site.call("session_finish", serde_json::json!({ "sessionId": 1 })).await;
    assert_eq!(finish.status, StatusCode::UNPROCESSABLE_ENTITY);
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
    for path in [
        outside.clone(),
        folder.join("../../elsewhere.zip"),
        folder.join("../tilde_user.db"),
        folder.to_path_buf(),
        folder.join("missing.zip"),
    ] {
        let path = path.to_str().unwrap();
        assert_eq!(site.get(&format!("/api/backup_download?path={path}")).await.status, StatusCode::NOT_FOUND, "{path}");
        let restored = site.call("backup_restore", serde_json::json!({ "path": path })).await;
        assert_eq!(restored.status, StatusCode::UNPROCESSABLE_ENTITY, "{path}");
    }
}
