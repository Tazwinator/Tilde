//! Command-level tests: the real command functions, called on an `AppState`
//! over the bundled content DB and a fresh user DB.

use super::*;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc;

mod adults;
mod articles_phrases;
mod backups;
mod lessons;
mod life;
mod moved;
mod own;
mod progress;
mod progression;
mod speaking;
mod stories;
mod tenses;
mod topics;
mod tricky_words;
mod undo;
mod update;
mod year;

/// A session on a page without a microphone, as nearly every test wants one.
fn session_start(state: &AppState, kind: SessionKind) -> SessionStart {
    super::session_start(state, kind, None)
}

// Backups are written by a thread of their own. A test that looks at them has
// to wait until it is done.

fn session_finish(state: &AppState, session_id: i64) -> SessionSummary {
    let summary = super::session_finish(state, session_id).unwrap();
    state.keeper.wait(Duration::from_secs(20));
    summary
}

fn backup_folder(state: &AppState) -> BackupFolder {
    state.keeper.wait(Duration::from_secs(20));
    super::backup_folder(state)
}

/// Restores these bytes, as the screen sends them.
fn backup_import(state: &AppState, bytes: Vec<u8>) -> Result<(), String> {
    super::backup_import(state, base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// What the tests drive: the same `AppState` a shell would hold, with the
/// commands called on it directly.
struct TestApp(AppState);

impl TestApp {
    fn state(&self) -> &AppState {
        &self.0
    }
}

fn mock_app() -> TestApp {
    mock_app_speaking(tts::Tts::off)
}

fn mock_app_speaking(tts: impl FnOnce(&Path) -> tts::Tts) -> TestApp {
    let app_dir = fresh_app_dir();
    let user = db::open(&user_db_path(&app_dir)).unwrap();
    let tts = tts(&app_dir);
    mock_app_over(app_dir, user, tts)
}

/// A new, empty data directory.
fn fresh_app_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let app_dir = std::env::temp_dir().join(format!(
        "tilde_cmd_test_{}_{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&app_dir);
    std::fs::create_dir_all(&app_dir).unwrap();
    app_dir
}

/// An app over a data directory and progress connection the test made.
fn mock_app_over(app_dir: PathBuf, user: Connection, tts: tts::Tts) -> TestApp {
    let content = ContentDb::open(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src-tauri/resources/content.db"
    )))
    .unwrap();
    TestApp(AppState::new(content, user, tts, app_dir))
}

/// Runs `f` against a fresh mock app on its own thread, failing (rather than
/// hanging the test run) if it doesn't return — e.g. a mutex re-lock deadlock.
fn with_app<T: Send + 'static>(f: impl FnOnce(&TestApp) -> T + Send + 'static) -> T {
    with(mock_app, f)
}

fn with<T: Send + 'static>(
    app: impl FnOnce() -> TestApp + Send + 'static,
    f: impl FnOnce(&TestApp) -> T + Send + 'static,
) -> T {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let app = app();
        let _ = tx.send(f(&app));
    });
    match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(v) => v,
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("command did not return (deadlock?)"),
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("command panicked"),
    }
}

#[test]
fn commands_that_read_settings_do_not_deadlock() {
    with_app(|app| {
        let profile = profile_get(app.state());
        assert_eq!(profile.definition_lang, settings_get(app.state()).definition_lang);

        let start = session_start(app.state(), SessionKind::Standard);
        assert!(!start.rounds.is_empty());

        let hits = word_search(app.state(), "hablar".into(), 5);
        assert!(hits.iter().any(|h| h.lemma == "hablar"));
        assert!(content_credits(app.state()).contains("Wiktionary"));
        assert!(content_credits(app.state()).contains("Wikcionario"));

        let hablar = hits.iter().find(|h| h.lemma == "hablar").unwrap();
        let detail = word_detail(app.state(), hablar.word_id).expect("word detail");
        assert_eq!(detail.word.word_id, hablar.word_id);
        let conj = detail.conjugations.expect("hablar has a conjugation table");
        assert!(conj.iter().any(|r| r.tense == "pretérito" && r.person == "yo" && r.form == "hablé"));
    });
}

/// Top-level keys of each `Round` variant as declared in `src/lib/contract.ts`,
/// keyed by the variant's `type` tag.
fn ts_round_keys() -> HashMap<String, Vec<String>> {
    let ts = include_str!("../../../src/lib/contract.ts");
    let start = ts.find("export type Round =").expect("Round type in contract.ts");
    let end = start + ts[start..].find(";\n\n").expect("end of Round type");
    let mut out = HashMap::new();
    for variant in ts[start..end].split("| ({").skip(1) {
        let body = variant.split("})").next().unwrap();
        let mut keys: Vec<String> = body
            .split(';')
            .filter_map(|field| field.split(':').next())
            .map(|k| k.trim().trim_end_matches('?').to_string())
            .filter(|k| !k.is_empty())
            .collect();
        let tag = body.split('"').nth(1).expect("type tag").to_string();
        keys.sort();
        out.insert(tag, keys);
    }
    out
}

#[test]
fn round_wire_format_matches_contract_ts() {
    let word = tilde_core::types::WordCard {
        word_id: 1,
        lemma: "hablar".into(),
        pos: None,
        rank: 1,
        gloss_en: None,
        gloss_es: None,
        article: None,
        gender: None,
        ipa: None,
    };
    let samples = vec![
        Round::NewWord { id: 0, word: word.clone(), own: false, topic: None, adult_note: None, example_es: None, example_en: None, audio_base64: None },
        Round::Choice {
            id: 0,
            word_id: 1,
            prompt: String::new(),
            prompt_lang: "es".into(),
            options: vec![],
            answer_index: 0,
            audio_base64: None,
            grammar: None,
            phrase: None,
        },
        Round::TrickyWord {
            id: 0,
            word,
            example_es: None,
            example_en: None,
            synonyms: vec![],
            mixed_up: None,
            audio_base64: None,
        },
        Round::NewPhrase {
            id: 0,
            phrase: tilde_core::types::PhraseCard { es: String::new(), en: String::new() },
            own: false,
            example_es: None,
            example_en: None,
            audio_base64: None,
        },
        Round::Article {
            id: 0,
            word_id: 1,
            noun: String::new(),
            gloss: String::new(),
            article: "la".into(),
            gender: "f".into(),
            ending: None,
            exception: false,
            audio_base64: None,
        },
        Round::Match { id: 0, pairs: vec![] },
        Round::Listen { id: 0, word_id: 1, es: String::new(), en: None, audio_base64: None, options: vec![], answer_index: 0 },
        Round::ListenType {
            id: 0,
            word_id: 1,
            sentence_es: String::new(),
            sentence_en: None,
            form: String::new(),
            audio_base64: None,
            answer: String::new(),
        },
        Round::Build {
            id: 0,
            word_id: 1,
            sentence_es: String::new(),
            sentence_en: String::new(),
            tiles: vec![],
            answer: String::new(),
            phrase: None,
        },
        Round::Cloze {
            id: 0,
            word_id: 1,
            sentence_es: String::new(),
            sentence_en: String::new(),
            options: vec![],
            answer_index: 0,
            grammar: None,
            phrase: None,
        },
        Round::Conjugation {
            id: 0,
            word_id: 1,
            verb: String::new(),
            verb_en: None,
            tense: String::new(),
            person: String::new(),
            answer: String::new(),
            hint: String::new(),
            twins: vec![],
        },
        Round::Write {
            id: 0,
            word_id: 1,
            meaning: String::new(),
            sentence_es: None,
            sentence_en: None,
            answer: String::new(),
            hint: String::new(),
            audio_base64: None,
            phrase: None,
        },
        Round::Speak { id: 0, word_id: 1, sentence_es: String::new(), sentence_en: None, audio_base64: None },
        Round::ReviewCard {
            id: 0,
            word_id: 1,
            es: String::new(),
            en: String::new(),
            article: None,
            gender: None,
            example_es: None,
            example_en: None,
            audio_base64: None,
            phrase: None,
            adult_note: None,
        },
    ];

    let mut rust: HashMap<String, Vec<String>> = HashMap::new();
    for round in &samples {
        let json = serde_json::to_value(round).unwrap();
        let obj = json.as_object().unwrap();
        let mut keys: Vec<String> = obj.keys().cloned().collect();
        keys.sort();
        rust.insert(obj["type"].as_str().unwrap().to_string(), keys);
    }
    assert_eq!(rust, ts_round_keys());
}

#[test]
fn srt_import_matches_words_from_content_db() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nNo quiero ir a la escuela hoy.\n\n\
               2\n00:00:04,000 --> 00:00:06,000\n¿Dónde está la casa de tu madre?\n\n\
               3\n00:00:07,000 --> 00:00:09,000\nMi hermano vive en Madrid con su mujer.\n";
    let (report, listed) = with_app(move |app| {
        let report = srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        (report, sentences_list(app.state(), None, None).sentences)
    });
    assert_eq!(report.sentences_found, 3);
    assert!(report.sentences_added > 0, "{report:?}");
    assert!(!report.top_words.is_empty());
    assert_eq!(listed.len() as i64, report.sentences_added);

    // the same file again adds nothing new
    let again = with_app(move |app| {
        srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        let second = srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        (second.sentences_added, sentences_list(app.state(), None, None).sentences.len())
    });
    assert_eq!(again, (0, listed.len()));
}

#[test]
fn a_file_that_is_not_spanish_is_told_apart_from_one_with_nothing_new() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nNo quiero ir a la escuela hoy.\n\n\
               2\n00:00:04,000 --> 00:00:06,000\nMi hermano vive en Madrid con su mujer.\n";
    let notes = "The meeting moved to Thursday afternoon at three.\n\
                 fn main() { println!(\"hello world\"); return; }\n\
                 name,email,phone number,city of birth\n";
    let (first, again, other) = with_app(move |app| (mine(app, "a.srt", srt), mine(app, "a.srt", srt), mine(app, "notes.txt", notes)));
    assert_eq!((first.sentences_recognised, first.sentences_added), (2, 2), "{first:?}");
    // the same file again: recognised, but nothing new
    assert_eq!((again.sentences_recognised, again.sentences_added), (2, 0), "{again:?}");
    // not Spanish: sentences, none of them recognised
    assert!(other.sentences_found > 0, "{other:?}");
    assert_eq!((other.sentences_recognised, other.sentences_added), (0, 0), "{other:?}");
}

#[test]
fn a_sentence_from_another_file_is_not_mined_twice() {
    let first = "1\n00:00:01,000 --> 00:00:03,000\nNo quiero ir a la escuela hoy.\n\n\
                 2\n00:00:04,000 --> 00:00:06,000\nMi hermano vive en Madrid con su mujer.\n";
    // the same lines as another subtitler wrote them, and one new one
    let second = "1\n00:00:01,000 --> 00:00:03,000\n- No quiero ir a la escuela, hoy...\n\n\
                  2\n00:00:04,000 --> 00:00:06,000\n¡MI HERMANO vive en Madrid con su mujer!\n\n\
                  3\n00:00:07,000 --> 00:00:09,000\n¿Dónde está la casa de tu madre?\n";
    let (added, listed) = with_app(move |app| {
        srt_import(app.state(), "uno.srt".into(), first.into()).unwrap();
        let report = srt_import(app.state(), "dos.srt".into(), second.into()).unwrap();
        (report.sentences_added, sentences_list(app.state(), None, None).sentences)
    });
    assert_eq!(added, 1, "{listed:?}");
    assert_eq!(listed.len(), 3);
    assert_eq!(listed[0].es, "¿Dónde está la casa de tu madre?");
}

/// Imports `text` as a subtitle file called `title`.
fn mine(app: &TestApp, title: &str, text: &str) -> ImportReport {
    srt_import(app.state(), title.into(), text.into()).unwrap()
}

/// Whether a mined sentence is linked to the word with exactly this lemma.
fn mined_word(app: &TestApp, lemma: &str) -> bool {
    let word_id = word_id(app, lemma);
    let state = app.state();
    let conn = state.user.lock().unwrap();
    conn.query_row("SELECT EXISTS(SELECT 1 FROM mined_words WHERE word_id = ?1)", [word_id], |r| r.get(0))
        .unwrap()
}

#[test]
fn subtitle_mining_credits_estar_saber_and_te() {
    let srt = "1\n00:00:01,000 --> 00:00:04,000\nMi madre está en casa y no sé si quiere té.\n";
    with_app(move |app| {
        mine(app, "test.srt", srt);
        // "está", "sé" and "té" are not the stopwords "esta", "se" and "te"
        for lemma in ["estar", "saber", "té"] {
            assert!(mined_word(app, lemma), "{lemma} not linked");
        }
    });
}

#[test]
fn an_ellipsis_split_sentence_is_mined_whole() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nSi me hubieras dicho la verdad...\n\n\
               2\n00:00:03,500 --> 00:00:05,000\n...no estaríamos aquí ahora.\n";
    let listed = with_app(move |app| {
        mine(app, "test.srt", srt);
        sentences_list(app.state(), None, None).sentences
    });
    let texts: Vec<&str> = listed.iter().map(|s| s.es.as_str()).collect();
    assert_eq!(texts, ["Si me hubieras dicho la verdad... no estaríamos aquí ahora."]);
}

#[test]
fn sentences_that_differ_in_a_number_are_both_mined() {
    let first = "1\n00:00:01,000 --> 00:00:03,000\nTengo 30 años y dos hijos.\n";
    let second = "1\n00:00:01,000 --> 00:00:03,000\nTengo 40 años y dos hijos.\n";
    let (added, again) = with_app(move |app| {
        mine(app, "uno.srt", first);
        let added = mine(app, "dos.srt", second).sentences_added;
        (added, mine(app, "dos.srt", second).sentences_added)
    });
    assert_eq!((added, again), (1, 0));
}

#[test]
fn lines_with_nothing_to_learn_are_not_mined() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\n1, 2, 3.\n\n\
               2\n00:00:04,000 --> 00:00:06,000\nSí, sí, ya voy.\n";
    let report = with_app(move |app| mine(app, "test.srt", srt));
    assert_eq!((report.sentences_found, report.sentences_added), (2, 0), "{report:?}");
}

#[test]
fn a_decomposed_subtitle_file_is_stored_composed() {
    // as macOS tools write it: "a" + U+0301 for "á"
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nMi madre esta\u{301} en casa.\n";
    with_app(move |app| {
        mine(app, "test.srt", srt);
        assert_eq!(sentences_list(app.state(), None, None).sentences[0].es, "Mi madre est\u{e1} en casa.");
        assert!(mined_word(app, "estar"), "estar not linked");

        // a sentence an older version stored decomposed is still recognised
        app.state()
            .user
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO mined(es, source, created_at) VALUES ('Man\u{303}ana no quiero ir a la escuela.', 'vieja.srt', 0)",
                [],
            )
            .unwrap();
        assert_eq!(mine(app, "otra.srt", "Ma\u{f1}ana no quiero ir a la escuela.").sentences_added, 0);
    });
}

fn count(app: &TestApp, table: &str) -> i64 {
    let state = app.state();
    let conn = state.user.lock().unwrap();
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn backups_of_kind(app: &TestApp, kind: &str) -> Vec<tilde_core::types::BackupInfo> {
    backup_folder(app.state())
        .backups
        .into_iter()
        .filter(|b| b.kind == kind)
        .collect()
}

fn zip_with(meta: &str, db: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("meta.json", opts).unwrap();
    zip.write_all(meta.as_bytes()).unwrap();
    zip.start_file("user.db", opts).unwrap();
    zip.write_all(db).unwrap();
    zip.finish().unwrap().into_inner()
}

fn answer(app: &TestApp, start: &SessionStart, index: usize, correct: bool) -> RoundFeedback {
    try_answer(app, start, index, correct).unwrap()
}

fn try_answer(
    app: &TestApp,
    start: &SessionStart,
    index: usize,
    correct: bool,
) -> Result<RoundFeedback, String> {
    submit(app, start, index, correct, 1000, None)
}

fn submit(
    app: &TestApp,
    start: &SessionStart,
    index: usize,
    correct: bool,
    duration_ms: i64,
    quality: Option<i32>,
) -> Result<RoundFeedback, String> {
    let result = RoundResult {
        round_index: index,
        correct,
        duration_ms,
        quality,
        missed_word_ids: vec![],
        given: None,
        word_correct: None,
    };
    round_submit(app.state(), start.session_id, match_round_id(&start.rounds[index]), result)
}

/// The first round that asks something (not an intro card).
fn first_quiz(start: &SessionStart) -> usize {
    start.rounds.iter().position(|r| !matches!(r, Round::NewWord { .. } | Round::NewPhrase { .. } | Round::TrickyWord { .. })).expect("a round that isn't an intro")
}

/// The words a round asks about; none for an intro card, which only shows one, or a question about
/// grammar.
fn quizzed(round: &Round) -> Vec<i64> {
    match round {
        Round::NewWord { .. } | Round::NewPhrase { .. } | Round::TrickyWord { .. } => vec![],
        Round::Choice { grammar: Some(_), .. } | Round::Cloze { grammar: Some(_), .. } => vec![],
        Round::Match { pairs, .. } => pairs.iter().map(|p| p.word_id).collect(),
        Round::Choice { word_id, .. }
        | Round::Listen { word_id, .. }
        | Round::ListenType { word_id, .. }
        | Round::Build { word_id, .. }
        | Round::Cloze { word_id, .. }
        | Round::Article { word_id, .. }
        | Round::Conjugation { word_id, .. }
        | Round::Write { word_id, .. }
        | Round::Speak { word_id, .. }
        | Round::ReviewCard { word_id, .. } => vec![*word_id],
    }
}

/// Runs `f` on the app's own progress connection.
fn user<T>(app: &TestApp, f: impl FnOnce(&Connection) -> T) -> T {
    f(&app.state().user.lock().unwrap())
}

/// Every word that can be taught, commonest first.
fn teachable(app: &TestApp) -> Vec<tilde_core::types::WordCard> {
    app.state().content.lock().unwrap().new_candidates(usize::MAX, &HashSet::new())
}

/// (stability, state) of the word's card, if it has one.
fn card(app: &TestApp, word_id: i64) -> Option<(f64, i64)> {
    user(app, |conn| {
        conn.query_row("SELECT stability, state FROM cards WHERE word_id = ?1", [word_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()
    })
}

fn earned(app: &TestApp) -> Vec<String> {
    badges_list(app.state()).into_iter().filter(|b| b.earned_at.is_some()).map(|b| b.id).collect()
}

fn ids(badges: &[Badge]) -> Vec<&str> {
    badges.iter().map(|b| b.id.as_str()).collect()
}

/// Ids no word has: what a card is left with when its word leaves the
/// dictionary in a later build.
fn orphan_ids(app: &TestApp, n: i64) -> Vec<i64> {
    let state = app.state();
    let highest = state.content.lock().unwrap().word_ids().iter().copied().max().unwrap();
    (0..n).map(|k| highest + 1000 + k).collect()
}

/// Cards for `word_ids`, known for a good while (`state` 2) or still being
/// learned (1), and due since `due_ts`.
fn insert_cards(app: &TestApp, word_ids: &[i64], state: i64, due_ts: i64) {
    user(app, |conn| {
        for id in word_ids {
            conn.execute(
                "INSERT INTO cards(word_id, stability, difficulty, due_ts, last_review_ts, reps, lapses, state)
                 VALUES (?1, 100.0, 5.0, ?2, 0, 3, 0, ?3)",
                [*id, due_ts, state],
            )
            .unwrap();
        }
    })
}

/// Plays the first round of a fresh session and finishes it.
fn play_one_round(app: &TestApp) {
    let start = session_start(app.state(), SessionKind::Standard);
    answer(app, &start, 0, true);
    session_finish(app.state(), start.session_id);
}

#[test]
fn xp_is_saved_as_it_is_earned_not_only_when_the_session_ends() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let earned: i64 = (0..start.rounds.len())
            .map(|i| i64::from(answer(app, &start, i, true).xp_gained))
            .sum();
        assert!(earned > 0);
        // walked away without finishing: the XP and the session still count
        let profile = profile_get(app.state());
        assert_eq!((profile.xp, profile.sessions_total), (earned, 1));

        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(summary.xp, earned);
        let profile = profile_get(app.state());
        assert_eq!((profile.xp, profile.sessions_total), (earned, 1), "finishing counted it twice");
    });
}

#[test]
fn a_level_up_is_reported_when_lifetime_xp_crosses_a_level() {
    with_app(|app| {
        {
            let state = app.state();
            let conn = state.user.lock().unwrap();
            conn.execute("INSERT INTO events(ts, kind, xp) VALUES (0, 'session', 495)", [])
                .unwrap();
        }
        let start = session_start(app.state(), SessionKind::Standard);
        let level_ups: Vec<i32> = (0..start.rounds.len())
            .filter_map(|i| answer(app, &start, i, true).level_up)
            .map(|l| l.level)
            .collect();
        assert_eq!(level_ups, vec![1]);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(summary.level_up.map(|l| l.level), Some(1));
    });
}

#[test]
fn a_finished_session_leaves_a_snapshot_that_restores_after_a_reset() {
    with_app(|app| {
        play_one_round(app);
        let autos = backups_of_kind(app, "auto");
        assert_eq!(autos.len(), 1, "{autos:?}");
        let cards = count(app, "cards");
        assert!(cards > 0);

        progress_reset(app.state()).unwrap();
        assert_eq!(count(app, "cards"), 0);
        assert_eq!(backups_of_kind(app, "before-reset").len(), 1);

        backup_restore(app.state(), autos[0].path.clone()).unwrap();
        assert_eq!(count(app, "cards"), cards);
        assert!(backups_of_kind(app, "before-restore").is_empty(), "there was nothing to lose");
        backup_restore(app.state(), autos[0].path.clone()).unwrap();
        assert_eq!(backups_of_kind(app, "before-restore").len(), 1);
        // the restored connection is the live one: writes still land
        play_one_round(app);
        assert!(count(app, "round_log") >= 2);
    });
}

#[test]
fn a_bad_backup_is_refused_before_progress_is_touched() {
    with_app(|app| {
        let tener = word_search(app.state(), "tener".into(), 1)[0].word_id;
        word_mark_known(app.state(), tener).unwrap();

        let newer = {
            let path = std::env::temp_dir().join(format!("tilde_newer_{}.db", std::process::id()));
            let _ = std::fs::remove_file(&path);
            let conn = db::open(&path).unwrap();
            conn.pragma_update(None, "user_version", db::SCHEMA_VERSION + 1).unwrap();
            conn.pragma_update(None, "journal_mode", "DELETE").unwrap();
            drop(conn);
            std::fs::read(&path).unwrap()
        };
        let not_tilde = {
            let path = std::env::temp_dir().join(format!("tilde_other_{}.db", std::process::id()));
            let _ = std::fs::remove_file(&path);
            rusqlite::Connection::open(&path)
                .unwrap()
                .execute_batch("CREATE TABLE notes(body TEXT); INSERT INTO notes VALUES ('hola');")
                .unwrap();
            std::fs::read(&path).unwrap()
        };
        let meta = r#"{"app":"tilde","format":1}"#;
        let bad: Vec<(&str, Vec<u8>)> = vec![
            ("garbage", b"definitely not a zip".to_vec()),
            ("other app", zip_with(r#"{"app":"other"}"#, &not_tilde)),
            ("garbage db", zip_with(meta, b"SQLite format 3\0 but then nonsense")),
            ("not tilde's tables", zip_with(meta, &not_tilde)),
            ("newer schema", zip_with(meta, &newer)),
        ];
        for (what, bytes) in bad {
            let err = backup_import(app.state(), bytes).expect_err(what);
            assert!(!err.is_empty());
            assert_eq!(count(app, "cards"), 1, "{what} touched progress");
        }
        assert!(backups_of_kind(app, "before-restore").is_empty());
        assert_eq!(profile_get(app.state()).words_learning, 1);
    });
}

#[test]
fn reset_clears_everything_at_once_including_mined_sentences() {
    with_app(|app| {
        let srt = "1\n00:00:01,000 --> 00:00:03,000\nNo quiero ir a la escuela hoy.\n";
        srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        play_one_round(app);
        assert!(count(app, "mined_words") > 0);

        progress_reset(app.state()).unwrap();
        for (table, _) in db::TABLES {
            assert_eq!(count(app, table), 0, "{table} not cleared");
        }
    });
}

#[test]
fn backups_go_to_the_chosen_folder_and_it_survives_a_restore() {
    with_app(|app| {
        let state = app.state();
        assert!(backup_folder(app.state()).is_default);
        assert!(backup_folder_set(app.state(), Some("relative/path".into())).is_err());

        play_one_round(app);
        let synced = state.app_dir.join("Sync").join("Tilde");
        let folder = backup_folder_set(app.state(), Some(synced.to_string_lossy().into_owned())).unwrap();
        assert!(!folder.is_default);
        assert_eq!(std::path::PathBuf::from(&folder.dir), synced);
        let there = |folder: &BackupFolder| folder.backups.iter().filter(|b| Path::new(&b.path).starts_with(&synced)).count();
        assert_eq!(there(&folder), 1, "the new folder starts with a snapshot");
        assert_eq!(folder.backups.len(), 2, "those in Tilde's own folder are still there to choose from");

        let exported = backup_export(app.state()).unwrap();
        assert!(std::path::Path::new(&exported).starts_with(&synced));
        backup_restore(app.state(), exported).unwrap();
        assert_eq!(std::path::PathBuf::from(backup_folder(app.state()).dir), synced);

        assert!(backup_folder_set(app.state(), None).unwrap().is_default);
    });
}

#[test]
fn an_answer_that_comes_twice_is_graded_once_and_told_the_same() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let i = first_quiz(&start);
        let first = answer(app, &start, i, true);
        assert!(first.xp_gained > 0);
        // The screen didn't hear back, and sends it again. Perhaps it is the
        // combo or a new level that it has still to show.
        let again = answer(app, &start, i, true);
        assert_eq!(serde_json::to_value(&first).unwrap(), serde_json::to_value(&again).unwrap());
        assert_eq!(count(app, "round_log"), 1);
        assert_eq!(count(app, "reviews"), 1);
        assert_eq!(profile_get(app.state()).xp, i64::from(first.xp_gained));

        let summary = session_finish(app.state(), start.session_id);
        let events = count(app, "events");
        let summary_again = session_finish(app.state(), start.session_id);
        assert_eq!(serde_json::to_value(&summary).unwrap(), serde_json::to_value(&summary_again).unwrap());
        assert_eq!(ids(&summary_again.new_badges), ["first-session"], "the badge is only shown here");
        assert_eq!((count(app, "events"), count(app, "badges")), (events, 1));
    });
}

#[test]
fn an_answer_to_a_session_that_is_gone_is_never_taken_for_saved() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let gone = session_gone();
        let ghost = SessionStart { session_id: start.session_id + 1, ..start.clone() };
        assert_eq!(try_answer(app, &ghost, 0, true).unwrap_err(), gone);
        let round = match_round_id(&start.rounds[0]);
        assert_eq!(round_undo(app.state(), ghost.session_id, round, None).unwrap_err(), gone);
        assert_eq!(super::session_finish(app.state(), ghost.session_id).unwrap_err(), gone);
        assert_eq!(count(app, "round_log"), 0);

        // one that has ended takes no more answers either
        answer(app, &start, 0, true);
        session_finish(app.state(), start.session_id);
        assert_eq!(try_answer(app, &start, 1, true).unwrap_err(), gone);
        assert_eq!(count(app, "round_log"), 1);
    });
}

#[test]
fn no_session_has_the_number_of_one_from_before_a_restart() {
    let id = || with_app(|app| session_start(app.state(), SessionKind::Quick).session_id);
    let (one, other) = (id(), id());
    assert_ne!(one, other);
    for id in [one, other] {
        assert!(id > 1_700_000_000_000_000 && id < 9_007_199_254_740_991, "{id} doesn't fit into a JavaScript number");
    }
}

#[test]
fn a_session_that_cannot_be_finished_is_still_there_to_be_finished() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Quick);
        for i in 0..start.rounds.len() {
            answer(app, &start, i, true);
        }
        sql(app, "CREATE TEMP TRIGGER no_badge BEFORE INSERT ON main.badges WHEN NEW.id = 'perfect-session'
                  BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        let err = super::session_finish(app.state(), start.session_id).unwrap_err();
        assert!(err.starts_with("No se pudo guardar tu progreso"), "{err}");
        assert!(earned(app).iter().all(|id| id.starts_with("combo")), "part of it was saved: {:?}", earned(app));

        sql(app, "DROP TRIGGER no_badge");
        let summary = session_finish(app.state(), start.session_id);
        for badge in ["first-session", "perfect-session"] {
            assert!(ids(&summary.new_badges).contains(&badge), "{badge} is never shown");
        }
    });
}

#[test]
fn a_match_round_grades_each_pair_on_its_own() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let (index, pairs) = start
            .rounds
            .iter()
            .enumerate()
            .find_map(|(i, r)| match r {
                Round::Match { pairs, .. } => Some((i, pairs.clone())),
                _ => None,
            })
            .expect("a standard session has a match round");
        let missed = pairs[0].word_id;
        let result = RoundResult {
            round_index: index,
            correct: false,
            duration_ms: 5000,
            quality: None,
            missed_word_ids: vec![missed],
            given: None,
            word_correct: None,
        };
        round_submit(app.state(), start.session_id, match_round_id(&start.rounds[index]), result).unwrap();

        let state = app.state();
        let conn = state.user.lock().unwrap();
        for p in &pairs {
            let lapses: i64 = conn
                .query_row("SELECT lapses FROM cards WHERE word_id = ?1", [p.word_id], |r| r.get(0))
                .unwrap();
            assert_eq!(lapses, i64::from(p.word_id == missed), "{}", p.es);
        }
    });
}

fn new_word_ids(start: &SessionStart) -> Vec<i64> {
    start
        .rounds
        .iter()
        .filter_map(|r| match r {
            Round::NewWord { word, .. } => Some(word.word_id),
            _ => None,
        })
        .collect()
}

#[test]
fn starting_a_session_creates_no_cards_until_rounds_are_answered() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        assert!(!new_word_ids(&start).is_empty());
        assert_eq!(count(app, "cards"), 0, "an unplayed session left cards behind");
        answer(app, &start, 0, true);
        assert!(count(app, "cards") >= 1);
    });
}

#[test]
fn new_words_keep_coming_past_every_word_already_in_the_deck() {
    with_app(|app| {
        // the 300 most frequent teachable words are already known
        let first = {
            let state = app.state();
            let content = state.content.lock().unwrap();
            content.new_candidates(300, &HashSet::new())
        };
        for w in &first {
            word_mark_known(app.state(), w.word_id).unwrap();
        }
        let known: HashSet<i64> = first.iter().map(|w| w.word_id).collect();

        let mut seen = HashSet::new();
        for _ in 0..3 {
            let start = session_start(app.state(), SessionKind::Standard);
            let ids = new_word_ids(&start);
            assert!(ids.len() >= 2, "ran out of new words");
            for id in ids {
                assert!(!known.contains(&id), "reintroduced a known word");
                assert!(seen.insert(id), "same new word in two sessions");
            }
            for i in 0..start.rounds.len() {
                answer(app, &start, i, true);
            }
            session_finish(app.state(), start.session_id);
        }
    });
}

#[test]
fn stats_use_real_durations_and_run_oldest_to_newest() {
    with_app(|app| {
        {
            let state = app.state();
            let conn = state.user.lock().unwrap();
            let now = deck::now() as i64;
            conn.execute_batch(&format!(
                "INSERT INTO events(ts, kind, xp, duration_s) VALUES ({}, 'session', 50, 600);
                 INSERT INTO events(ts, kind, xp, duration_s) VALUES ({}, 'session', 100, 1200);
                 INSERT INTO round_log(ts, session_id, round_type, correct) VALUES
                   ({now}, 1, 'new_word', 1), ({now}, 1, 'new_word', 1), ({now}, 1, 'new_word', 1),
                   ({now}, 1, 'choice', 1), ({now}, 1, 'choice', 0);",
                now - 86_400,
                now - 15 * 86_400,
            ))
            .unwrap();
        }
        let stats = stats_get(app.state());
        let labels: Vec<&str> = stats.minutes_per_week.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, ["-7 sem", "-6 sem", "-5 sem", "-4 sem", "-3 sem", "-2 sem", "-1 sem", "ahora"]);
        let minutes: Vec<f64> = stats.minutes_per_week.iter().map(|p| p.value).collect();
        assert_eq!(minutes, [0.0, 0.0, 0.0, 0.0, 0.0, 20.0, 0.0, 10.0]);
        assert_eq!(stats.xp_per_week.last().map(|p| p.value), Some(50.0));
        // intros aren't answers: they count in neither accuracy nor the game mix
        assert_eq!(stats.accuracy_all_time, Some(0.5));
        assert!(stats.game_mix.iter().all(|g| g.label != "new_word"));
    });
}

#[test]
fn every_logged_round_type_has_a_label() {
    let defs = include_str!("../../../src/lib/defs.ts");
    let start = defs.find("const GAME_LABELS").expect("GAME_LABELS in defs.ts");
    let body = &defs[start..start + defs[start..].find("};").unwrap()];
    let labelled: HashSet<String> = body
        .lines()
        .filter_map(|l| l.trim().split_once(':'))
        .map(|(k, _)| k.trim().to_string())
        .collect();
    // a question on a set phrase goes by "phrase", whatever its kind
    let logged = ts_round_keys().into_keys().chain(["phrase".into()]);
    for tag in logged.filter(|t| session::is_answered(t)) {
        assert!(labelled.contains(&tag), "no label for round type {tag}");
    }
}

#[cfg(unix)]
#[test]
fn starting_a_session_does_not_wait_for_speech() {
    // a voice that takes half a second per phrase, like Piper on a cold start
    let slow_voice = |app_dir: &std::path::Path| {
        let espeak = tts::script(
            &app_dir.join("slow-espeak"),
            "out=\"\"\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-w\" ]; then out=\"$2\"; shift; fi\n  shift\ndone\nsleep 0.5\ncat > \"$out\"",
        );
        tts::Tts::with_espeak(app_dir, espeak)
    };
    with(
        move || mock_app_speaking(slow_voice),
        |app| {
            // done once for all of them, and by the shells as they start
            app.state().content.lock().unwrap().reading();
            let started = std::time::Instant::now();
            let start = session_start(app.state(), SessionKind::Standard);
            let took = started.elapsed();
            // 18 rounds at half a second each would be 9 s and more
            assert!(took < Duration::from_secs(2), "session_start took {took:?}");

            // ...and the first round's audio turns up in the background
            let Round::NewWord { word, .. } = &start.rounds[0] else { panic!("first round is an intro") };
            let state = app.state();
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while state.tts.cached(&word.lemma, Pace::Normal).is_none() {
                assert!(std::time::Instant::now() < deadline, "audio for {} never arrived", word.lemma);
                std::thread::sleep(Duration::from_millis(50));
            }
        },
    );
}

#[cfg(unix)]
#[test]
fn a_slower_pace_holds_for_whatever_tilde_says() {
    use base64::Engine;
    // a voice whose clips say at what pace they were made
    let voice = |app_dir: &std::path::Path| {
        tts::Tts::with_espeak(app_dir, tts::script(&app_dir.join("espeak"), r#"echo "$4 $(cat) $(printf %0999d 0)" > "$7""#))
    };
    let said = |b64: Option<String>| {
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64.expect("audio")).unwrap();
        String::from_utf8(bytes).unwrap().split_once(" 000").unwrap().0.to_string()
    };
    with(
        move || mock_app_speaking(voice),
        move |app| {
            let state = app.state();
            let settings = settings_get(state);
            assert_eq!(settings.speech_pace, Pace::Normal, "until another is picked");
            // what is asked for from now on
            for (pace, words) in [(Pace::Normal, "150"), (Pace::Slow, "105"), (Pace::Slower, "80")] {
                let saved = settings_set(state, Settings { speech_pace: pace, ..settings.clone() }).unwrap();
                assert_eq!((saved.speech_pace, settings_get(state).speech_pace), (pace, pace));
                assert_eq!(said(tts_speak(state, "hola".into())), format!("{words} hola"));
            }
            // what is made ready for a session, and what comes along with one
            let start = session_start(state, SessionKind::Quick);
            let Round::NewWord { word, .. } = &start.rounds[0] else { panic!("first round is an intro") };
            let deadline = std::time::Instant::now() + Duration::from_secs(20);
            while state.tts.cached(&word.lemma, Pace::Slower).is_none() {
                assert!(std::time::Instant::now() < deadline, "audio for {} never arrived", word.lemma);
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(state.tts.cached(&word.lemma, Pace::Normal), None);
            let again = session_start(state, SessionKind::Quick);
            let Round::NewWord { word, audio_base64, .. } = &again.rounds[0] else { panic!("first round is an intro") };
            assert_eq!(said(audio_base64.clone()), format!("80 {}", word.lemma));

            // a page of an older Tilde, still open, doesn't know of the setting
            let old = r#"{"definitionLang":"en","sessionLength":"quick","soundEnabled":true,"targetLang":"es"}"#;
            assert_eq!(serde_json::from_str::<Settings>(old).unwrap().speech_pace, Pace::Normal);
        },
    );
}

#[test]
fn one_command_panicking_does_not_take_the_rest_down() {
    with_app(|app| {
        let state = app.state();
        // a command panics while it holds the progress DB
        std::thread::scope(|s| {
            let _ = s
                .spawn(|| {
                    let _held = state.user.lock().unwrap();
                    panic!("simulated bug in a command");
                })
                .join();
        });
        assert!(state.user.is_poisoned());
        assert_eq!(profile_get(app.state()).xp, 0);
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(answer(app, &start, first_quiz(&start), true).combo >= 1);
    });
}

#[test]
fn mined_words_are_the_ones_in_the_sentence_not_their_relatives() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\n¿Dónde está la casa de tu madre?\n\n\
               2\n00:00:04,000 --> 00:00:06,000\nMi hermano vive en Madrid con su mujer.\n";
    with_app(move |app| {
        srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        let id = |lemma: &str| word_search(app.state(), lemma.into(), 1)[0].word_id;
        let state = app.state();
        let mined = |word_id: i64| -> bool {
            state
                .user
                .lock()
                .unwrap()
                .query_row("SELECT EXISTS(SELECT 1 FROM mined_words WHERE word_id = ?1)", [word_id], |r| r.get(0))
                .unwrap()
        };
        for wanted in ["madre", "casa", "hermano", "mujer"] {
            assert!(mined(id(wanted)), "{wanted} not linked");
        }
        // "madre" is also the feminine of "padre", "casa" a form of "casar"...
        for wrong in ["padre", "casar", "hermana"] {
            assert!(!mined(id(wrong)), "{wrong} linked to a sentence that doesn't say it");
        }

        // ...and adding the sentence to the deck must not teach those instead
        let first = sentences_list(app.state(), None, None).sentences.into_iter().find(|s| s.es.contains("madre")).unwrap();
        sentence_add_to_deck(app.state(), first.id).unwrap();
        let padre = id("padre");
        let carded: bool = state
            .user
            .lock()
            .unwrap()
            .query_row("SELECT EXISTS(SELECT 1 FROM cards WHERE word_id = ?1)", [padre], |r| r.get(0))
            .unwrap();
        assert!(!carded, "adding a sentence about a mother put 'padre' in the deck");
    });
}

#[test]
fn each_session_card_says_how_many_reviews_it_goes_over() {
    const KINDS: [(&str, SessionKind); 4] =
        [("quick", SessionKind::Quick), ("standard", SessionKind::Standard), ("deep", SessionKind::Deep), ("review_only", SessionKind::ReviewOnly)];
    // LEARN-06: every card used to show all that was waiting
    for waiting in [0, 3, 12, 150] {
        with_app(move |app| {
            let words: Vec<i64> = teachable(app)[..200].iter().map(|w| w.word_id).collect();
            let (due, later) = words.split_at(waiting);
            insert_cards(app, due, 2, 0);
            insert_cards(app, later, 2, day::in_days(3) as i64);
            let home = profile_get(app.state());
            assert_eq!(home.reviews_due, waiting as i64);
            for (key, kind) in KINDS {
                let promised = home.reviews_by_kind[key] as usize;
                assert_eq!(promised == 0, waiting == 0, "{key}");
                for _ in 0..3 {
                    let start = session_start(app.state(), kind);
                    let asked: HashSet<i64> = start.rounds.iter().filter(|r| !matches!(r, Round::Article { .. } | Round::Conjugation { .. })).flat_map(quizzed).collect();
                    let served = due.iter().filter(|word| asked.contains(word)).count();
                    // a few more at most, in the places that nothing else took
                    assert!((promised..=promised + 8).contains(&served), "{key} with {waiting} waiting: {promised} promised, {served} served");
                }
            }
        });
    }
}

#[test]
fn each_session_card_says_how_many_new_words_it_brings() {
    with_app(|app| {
        let promised = |app: &TestApp| {
            let counts = profile_get(app.state()).new_words_by_kind;
            ["quick", "standard", "deep", "review_only"].map(|k| counts.get(k).copied().expect(k))
        };
        // ...and a session started now brings exactly that many
        let brought = |app: &TestApp| {
            [SessionKind::Quick, SessionKind::Standard, SessionKind::Deep, SessionKind::ReviewOnly]
                .map(|kind| new_word_ids(&session_start(app.state(), kind)).len() as i64)
        };
        // with no words to play games with yet, a session teaches twice as many
        assert_eq!(promised(app), [4, 6, 12, 0]);
        assert_eq!(brought(app), promised(app));

        let words = teachable(app);
        let twenty: Vec<i64> = words[..20].iter().map(|w| w.word_id).collect();
        insert_cards(app, &twenty, 1, 0);
        assert_eq!(promised(app), [2, 3, 6, 0]);
        assert_eq!(brought(app), promised(app));

        // nearly everything learned: only what is left
        let all_but_three: Vec<i64> = words[20..words.len() - 3].iter().map(|w| w.word_id).collect();
        sql(app, "BEGIN");
        insert_cards(app, &all_but_three, 2, i64::MAX);
        sql(app, "COMMIT");
        assert_eq!(promised(app), [2, 3, 3, 0]);
        assert_eq!(brought(app), promised(app));
        let last: Vec<i64> = words[words.len() - 3..].iter().map(|w| w.word_id).collect();
        insert_cards(app, &last, 2, i64::MAX);
        assert_eq!(promised(app), [0, 0, 0, 0]);
        assert_eq!(brought(app), promised(app));
    });
}

#[test]
fn spanish_first_shows_spanish_definitions() {
    with_app(|app| {
        let mut s = settings_get(app.state());
        s.definition_lang = "es".into();
        settings_set(app.state(), s).unwrap();
        let casa = word_search(app.state(), "casa".into(), 1).remove(0);
        assert_eq!(casa.gloss_es.as_deref(), Some("Edificio donde se vive"));

        // an intro card's word carries it, and "es → meaning" choices offer definitions
        let start = session_start(app.state(), SessionKind::Deep);
        let spanish = start.rounds.iter().any(|r| match r {
            Round::Choice { prompt_lang, options, answer_index, .. } if prompt_lang == "es" => {
                options[*answer_index as usize].split_whitespace().count() > 2
            }
            _ => false,
        });
        assert!(spanish, "no choice round offered a Spanish definition");
    });
}

// --- storage and safety ------------------------------------------------------

/// Runs SQL on the app's own progress connection. A TEMP trigger made here
/// makes that connection's writes to a table fail, as a full or failing disk
/// would, without touching the file.
fn sql(app: &TestApp, sql: &str) {
    app.state().user.lock().unwrap().execute_batch(sql).unwrap();
}

const CARDS_CANNOT_BE_WRITTEN: &str =
    "CREATE TEMP TRIGGER no_cards BEFORE INSERT ON main.cards BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;";

fn cards_in(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get(0)).unwrap()
}

/// A closed progress DB at `app_dir` holding `cards` cards.
fn progress_with_cards(app_dir: &Path, cards: i64) -> Connection {
    let conn = db::open(&user_db_path(app_dir)).unwrap();
    conn.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
         INSERT INTO cards(word_id, state) SELECT i, 2 FROM n WHERE ?1 > 0",
        [cards],
    )
    .unwrap();
    conn
}

/// Progress with `cards` cards, as an earlier Tilde left it.
fn progress_of_version(app_dir: &Path, version: i64, cards: i64) -> Connection {
    let conn = db::at_version(&user_db_path(app_dir), version);
    for word_id in 1..=cards {
        conn.execute("INSERT INTO cards(word_id, stability, state) VALUES (?1, 12.5, 2)", [word_id]).unwrap();
        conn.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, 1767000000, 3)", [word_id]).unwrap();
    }
    conn
}

/// A backup zip of some other progress with `cards` cards in it.
fn backup_with_cards(cards: i64) -> Vec<u8> {
    let dir = fresh_app_dir();
    let conn = progress_with_cards(&dir, cards);
    std::fs::read(backup::write(&conn, &dir, backup::Kind::Manual).unwrap().path).unwrap()
}

/// An app whose progress went bad while it was running: `object`'s root page
/// is unreadable, the rest of the file is fine.
fn app_with_damaged(object: &'static str) -> impl FnOnce() -> TestApp {
    move || {
        let app_dir = fresh_app_dir();
        drop(progress_with_cards(&app_dir, 20));
        db::damage_page(&user_db_path(&app_dir), object);
        let user = db::connect(&user_db_path(&app_dir)).unwrap();
        let tts = tts::Tts::off(&app_dir);
        mock_app_over(app_dir, user, tts)
    }
}

#[test]
fn a_restore_reaches_another_connection_to_the_same_progress() {
    with_app(|app| {
        let state = app.state();
        let path = user_db_path(&state.app_dir);
        // a second Tilde that slipped through, or any other program with the file open
        let other = db::connect(&path).unwrap();
        assert_eq!(cards_in(&other), 0);

        backup_import(app.state(), backup_with_cards(4)).unwrap();
        assert_eq!(count(app, "cards"), 4);
        assert_eq!(cards_in(&other), 4, "the other connection is on a file that is no longer the progress");

        // and what it writes from now on lands where everyone reads
        db::set_setting(&other, "session_length", "deep").unwrap();
        assert_eq!(settings_get(app.state()).session_length, "deep");
        let fresh = db::connect(&path).unwrap();
        assert_eq!(db::get_setting(&fresh, "session_length").as_deref(), Some("deep"));

        let mode: String = fresh.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
        assert_eq!(db::schema_version(&fresh).unwrap(), db::SCHEMA_VERSION);
    });
}

#[test]
fn a_restore_works_when_the_live_progress_is_damaged() {
    with(app_with_damaged("cards"), |app| {
        assert!(backup_export(app.state()).is_err(), "the test database isn't damaged");

        backup_import(app.state(), backup_with_cards(4)).unwrap();
        assert_eq!(count(app, "cards"), 4);
        play_one_round(app);
        assert!(count(app, "cards") > 4, "the restored progress can't be written to");

        // what was replaced is kept, marked for what it is...
        let kept = backups_of_kind(app, "before-restore");
        assert_eq!(kept.len(), 1, "{kept:?}");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&kept[0].path).unwrap()).unwrap();
        let meta: serde_json::Value = serde_json::from_reader(zip.by_name("meta.json").unwrap()).unwrap();
        assert_eq!(meta["damaged"], true);
        // ...and can't be taken for a good backup later
        let cards = count(app, "cards");
        let err = backup_restore(app.state(), kept[0].path.clone()).expect_err("restored a damaged copy");
        assert!(err.starts_with("La copia está dañada"), "{err}");
        assert_eq!(count(app, "cards"), cards);
    });
}

#[test]
fn a_backup_with_another_page_size_restores() {
    let small_pages = {
        let path = fresh_app_dir().join("small.db");
        let mut conn = Connection::open(&path).unwrap();
        conn.execute_batch("PRAGMA page_size = 1024;").unwrap();
        db::migrate(&mut conn).unwrap();
        // enough to fill many pages, all of words that have not moved to another
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db");
        conn.execute("ATTACH ?1 AS content", [content]).unwrap();
        conn.execute("INSERT INTO cards(word_id, state) SELECT id, 2 FROM content.words ORDER BY id LIMIT 300", []).unwrap();
        conn.execute("DETACH content", []).unwrap();
        let page_size: i64 = conn.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap();
        assert_eq!(page_size, 1024);
        drop(conn);
        zip_with(r#"{"app":"tilde","format":1}"#, &std::fs::read(&path).unwrap())
    };
    with_app(move |app| {
        backup_import(app.state(), small_pages).unwrap();
        assert_eq!(count(app, "cards"), 300);
        play_one_round(app);
        assert!(count(app, "round_log") >= 1);
    });
}

#[test]
fn a_backup_from_before_versioning_restores_at_the_current_version() {
    let legacy = {
        let dir = fresh_app_dir();
        let conn = progress_of_version(&dir, 1, 6);
        conn.pragma_update(None, "user_version", 0).unwrap();
        conn.pragma_update(None, "journal_mode", "DELETE").unwrap();
        drop(conn);
        zip_with(r#"{"app":"tilde","format":1}"#, &std::fs::read(user_db_path(&dir)).unwrap())
    };
    with_app(move |app| {
        backup_import(app.state(), legacy).unwrap();
        assert_eq!(count(app, "cards"), 6);
        let state = app.state();
        assert_eq!(db::schema_version(&state.user.lock().unwrap()).unwrap(), db::SCHEMA_VERSION);
    });
}

/// The file is what the first version that ran on a server (288ed39, with
/// SQLite 3.50.2 and zip 6) saved after a week of play, so this fails if a
/// newer SQLite or zip, or a migration, stops reading what players have.
#[test]
fn a_backup_of_the_first_server_still_restores() {
    let old = include_bytes!("tests/backup-of-the-first-server.zip").to_vec();
    with_app(move |app| {
        backup_import(app.state(), old).unwrap();
        let rows = ["cards", "reviews", "round_log", "events", "badges", "mined", "mined_words"].map(|table| count(app, table));
        assert_eq!(rows, [60, 315, 321, 12, 4, 1, 3]);
        let card: (f64, f64, f64, i64, i64) = app
            .state()
            .user
            .lock()
            .unwrap()
            .query_row("SELECT stability, difficulty, due_ts, reps, lapses FROM cards WHERE word_id = 3", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
            .unwrap();
        assert_eq!(card, (0.30789288878440857, 9.837053298950195, 1794014602.1659744, 14, 4));
        assert_eq!(db::schema_version(&app.state().user.lock().unwrap()).unwrap(), db::SCHEMA_VERSION);
        play_one_round(app);
        assert_eq!(count(app, "round_log"), 322);
        // and what is saved from it restores too
        let again = std::fs::read(backup_export(app.state()).unwrap()).unwrap();
        backup_import(app.state(), again).unwrap();
        assert_eq!(count(app, "round_log"), 322);
    });
}

#[test]
fn a_damaged_progress_is_never_written_as_an_automatic_backup() {
    // a table no round touches, so a session can still be played
    with(app_with_damaged("mined"), |app| {
        play_one_round(app);
        assert_eq!(count(app, "round_log"), 1, "the round wasn't graded, so no backup was due");
        assert!(backups_of_kind(app, "auto").is_empty());
        let problem = backup_folder(app.state()).last_error.expect("the failed backup is reported");
        assert!(problem.message.contains("está dañado"), "{}", problem.message);

        // the first snapshot into a newly chosen folder is an automatic one too
        let state = app.state();
        let elsewhere = state.app_dir.join("Sync");
        let folder = backup_folder_set(app.state(), Some(elsewhere.to_string_lossy().into_owned())).unwrap();
        assert!(folder.backups.is_empty(), "{:?}", folder.backups);
        assert!(folder.last_error.is_some());

        // nor does a reset go ahead without its safety copy
        let err = progress_reset(app.state()).expect_err("reset without a backup");
        assert!(err.contains("está dañado"), "{err}");
        assert!(count(app, "cards") > 0);
    });
}

#[test]
fn a_round_that_cannot_be_saved_reports_an_error_and_can_be_retried() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let i = start.rounds.iter().position(|r| matches!(r, Round::Choice { .. })).unwrap();
        sql(app, CARDS_CANNOT_BE_WRITTEN);
        let err = try_answer(app, &start, i, true).expect_err("the card could not be written");
        assert!(err.starts_with("No se pudo guardar tu progreso"), "{err}");
        for table in ["cards", "reviews", "events", "round_log", "badges"] {
            assert_eq!(count(app, table), 0, "{table} kept part of a round that failed");
        }

        // the same round again, once the disk is back: an answer, not a repeat
        sql(app, "DROP TRIGGER no_cards");
        let feedback = try_answer(app, &start, i, true).unwrap();
        assert!(feedback.xp_gained > 0, "the retry was taken for a repeat");
        assert_eq!(feedback.combo, 1);
        answer(app, &start, i, true);
        assert_eq!(count(app, "round_log"), 1, "graded twice");
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.correct), (1, 1), "the failed attempt was counted");
        assert_eq!(summary.xp, i64::from(feedback.xp_gained));
    });
}

#[test]
fn a_round_that_fails_at_its_last_write_is_undone_in_full() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let Round::NewWord { word, .. } = &start.rounds[0] else { panic!("first round is an intro") };
        // everything but the round's log entry can be written
        sql(app, "CREATE TEMP TRIGGER no_log BEFORE INSERT ON main.round_log BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        for index in [0, 1] {
            assert!(try_answer(app, &start, index, true).is_err());
        }
        for table in ["cards", "reviews", "events", "round_log", "badges"] {
            assert_eq!(count(app, table), 0, "{table} kept part of a round that failed");
        }

        sql(app, "DROP TRIGGER no_log");
        let earned: i64 = [0, 1].iter().map(|i| i64::from(answer(app, &start, *i, true).xp_gained)).sum();
        assert!(earned > 0);
        // the session's row was made by an attempt that was rolled back; the
        // session must not go on updating a row that isn't there
        assert_eq!(profile_get(app.state()).xp, earned);
        // one intro and one answer
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.xp, summary.best_combo), (1, earned, 1));
        assert_eq!(summary.new_words, vec![word.lemma.clone()], "the intro was counted once per attempt");
        assert!((summary.minutes - 2.0 / 60.0).abs() < 1e-9, "the failed attempts were timed too: {}", summary.minutes);
    });
}

#[test]
fn a_round_whose_transaction_sqlite_ends_early_saves_nothing() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let quiz = start.rounds.iter().position(|r| matches!(r, Round::Choice { .. })).unwrap();
        // an earlier round is saved, so the session already has its row in `events`
        let earlier = (0..start.rounds.len()).find(|i| *i != quiz).unwrap();
        answer(app, &start, earlier, true);
        // one right answer short of the combo badge...
        app.state().sessions.lock().unwrap().get_mut(&start.session_id).unwrap().combo = 9;
        // ...whose insert finds the disk full. On that, SQLite ends the whole
        // transaction, not just the statement.
        sql(app, "CREATE TEMP TRIGGER disk_full BEFORE INSERT ON main.badges WHEN NEW.id = 'combo-10'
                  BEGIN SELECT RAISE(ROLLBACK, 'disk full'); END;");
        // rows per table, and the XP in `events`
        let saved = |app: &TestApp| {
            let rows = ["cards", "reviews", "events", "round_log", "badges"].map(|table| count(app, table));
            (rows, profile_get(app.state()).xp)
        };
        let (rows_before, xp_before) = saved(app);

        let err = try_answer(app, &start, quiz, true).expect_err("the round's transaction was gone");
        assert_eq!(saved(app), (rows_before, xp_before), "part of the round was saved on its own after the rollback");
        assert_eq!(err, "No se pudo guardar tu progreso: disk full", "the first failure is the one to report");

        // once there is room again the round counts, once, badge and all
        sql(app, "DROP TRIGGER disk_full");
        let feedback = try_answer(app, &start, quiz, true).unwrap();
        assert_eq!(feedback.combo, 10);
        assert!(feedback.new_badges.iter().any(|b| b.id == "combo-10"), "{:?}", feedback.new_badges);
        let (rows, xp) = saved(app);
        assert_eq!(rows[3], rows_before[3] + 1, "the round is in the log {} times", rows[3] - rows_before[3]);
        assert_eq!(xp, xp_before + i64::from(feedback.xp_gained));
    });
}

#[test]
fn settings_that_cannot_be_saved_are_reported_and_left_as_they_were() {
    with_app(|app| {
        for event in ["INSERT", "UPDATE"] {
            sql(app, &format!(
                "CREATE TEMP TRIGGER no_sound_{event} BEFORE {event} ON main.settings WHEN NEW.key = 'sound_enabled'
                 BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;"
            ));
        }
        let mut wanted = settings_get(app.state());
        assert_eq!((wanted.definition_lang.as_str(), wanted.sound_enabled), ("en", true));
        wanted.definition_lang = "es".into();
        wanted.sound_enabled = false;
        let err = settings_set(app.state(), wanted.clone()).expect_err("one of the settings could not be written");
        assert!(err.starts_with("No se pudo guardar tu progreso"), "{err}");
        let stored = settings_get(app.state());
        assert_eq!((stored.definition_lang.as_str(), stored.sound_enabled), ("en", true), "half of the settings were saved");

        sql(app, "DROP TRIGGER no_sound_INSERT; DROP TRIGGER no_sound_UPDATE;");
        let saved = settings_set(app.state(), wanted).unwrap();
        assert_eq!((saved.definition_lang.as_str(), saved.sound_enabled), ("es", false));
    });
}

#[test]
fn an_import_that_fails_midway_leaves_nothing_behind() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nNo quiero ir a la escuela hoy.\n\n\
               2\n00:00:04,000 --> 00:00:06,000\n¿Dónde está la casa de tu madre?\n\n\
               3\n00:00:07,000 --> 00:00:09,000\nMi hermano vive en Madrid con su mujer.\n";
    with_app(move |app| {
        // room for one more sentence, then the disk is full
        sql(app, "CREATE TEMP TRIGGER one_more BEFORE INSERT ON main.mined WHEN (SELECT COUNT(*) FROM mined) >= 1
                  BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        let err = srt_import(app.state(), "test.srt".into(), srt.into()).expect_err("the second sentence could not be written");
        assert!(err.starts_with("No se pudo guardar tu progreso"), "{err}");
        for table in ["mined", "mined_words", "badges"] {
            assert_eq!(count(app, table), 0, "{table} kept part of an import that failed");
        }

        sql(app, "DROP TRIGGER one_more");
        let report = srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        assert_eq!(report.sentences_added, 3);
        assert_eq!(count(app, "mined"), 3);
    });
}

#[test]
fn placement_that_cannot_be_saved_saves_nothing() {
    with_app(|app| {
        let answers: Vec<PlacementAnswer> = placement_start(app.state())
            .items
            .iter()
            .map(|item| PlacementAnswer { word_id: item.word_id, correct: true })
            .collect();
        // room for a few known words, then the disk is full
        sql(app, "CREATE TEMP TRIGGER no_room BEFORE INSERT ON main.cards WHEN (SELECT COUNT(*) FROM cards) >= 5
                  BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        let err = placement_submit(app.state(), answers.clone(), false).expect_err("most known words could not be written");
        assert!(err.starts_with("No se pudo guardar tu progreso"), "{err}");
        assert!(placement_status(app.state()).is_none(), "placement was recorded as done");
        for table in ["settings", "cards", "badges"] {
            assert_eq!(count(app, table), 0, "{table} kept part of a placement that failed");
        }

        sql(app, "DROP TRIGGER no_room");
        let result = placement_submit(app.state(), answers, false).unwrap();
        assert!(result.words_marked_known > 0);
        assert_eq!(count(app, "cards"), result.words_marked_known);
        assert_eq!(placement_status(app.state()).map(|p| p.frontier_rank), Some(result.frontier_rank));
    });
}

#[test]
fn marking_a_word_known_reports_a_failed_write() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\n¿Dónde está la casa de tu madre?\n";
    with_app(move |app| {
        srt_import(app.state(), "test.srt".into(), srt.into()).unwrap();
        let sentence = sentences_list(app.state(), None, None).sentences.remove(0);
        let casa = word_search(app.state(), "casa".into(), 1)[0].word_id;
        word_mark_known(app.state(), casa).unwrap();

        sql(app, CARDS_CANNOT_BE_WRITTEN);
        sql(app, "CREATE TEMP TRIGGER no_forgetting BEFORE DELETE ON main.cards BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        let madre = word_search(app.state(), "madre".into(), 1)[0].word_id;
        assert!(word_mark_known(app.state(), madre).is_err());
        assert!(word_reset(app.state(), casa).is_err());
        assert!(sentence_add_to_deck(app.state(), sentence.id).is_err());
        assert_eq!(count(app, "cards"), 1);
        assert!(!sentences_list(app.state(), None, None).sentences[0].in_deck, "the sentence says it is in the deck, but its words aren't");

        sql(app, "DROP TRIGGER no_cards; DROP TRIGGER no_forgetting;");
        sentence_add_to_deck(app.state(), sentence.id).unwrap();
        assert!(sentences_list(app.state(), None, None).sentences[0].in_deck);
        word_reset(app.state(), casa).unwrap();
        assert!(count(app, "cards") >= 1);
    });
}

#[test]
fn a_second_instance_cannot_take_the_lock() {
    let app_dir = fresh_app_dir();
    let first = lock_instance(&app_dir).unwrap().expect("the first instance takes the lock");
    assert!(lock_instance(&app_dir).is_err(), "two instances hold the same data directory");
    drop(first);
    // released with the process (here, the file), so a crash leaves nothing stale
    assert!(lock_instance(&app_dir).unwrap().is_some());
    // a directory that can't hold a lock file doesn't stop Tilde from starting
    assert!(lock_instance(&app_dir.join("missing")).unwrap().is_none());
}

// --- what gets taught, and when ------------------------------------------------

/// Takes the placement quiz as its page does: easiest question first, until too
/// many are missed. `right` says which questions are answered correctly (0 is
/// the easiest). Returns the result and the questions' word ranks.
fn place(app: &TestApp, right: impl Fn(usize) -> bool) -> (PlacementResult, Vec<i64>) {
    take_the_quiz(app, right, false)
}

fn take_the_quiz(app: &TestApp, right: impl Fn(usize) -> bool, again: bool) -> (PlacementResult, Vec<i64>) {
    let quiz = placement_start(app.state());
    let ranks = quiz.items.iter().map(|item| app.state().content.lock().unwrap().word(item.word_id).unwrap().rank).collect();
    let (mut answers, mut misses) = (Vec::new(), 0);
    for (nth, item) in quiz.items.iter().enumerate() {
        answers.push(PlacementAnswer { word_id: item.word_id, correct: right(nth) });
        misses += i32::from(!right(nth));
        if misses == quiz.stop_after_misses {
            break;
        }
    }
    (placement_submit(app.state(), answers, again).unwrap(), ranks)
}

/// Which placement questions are answered right, by `place`'s numbering.
type Right = fn(usize) -> bool;

#[test]
fn placement_leaves_no_teachable_word_between_known_and_new() {
    let answer_sets: [Right; 4] = [|_| false, |nth| nth < 5, |nth| nth < 9, |_| true];
    for right in answer_sets {
        with_app(move |app| {
            let (result, ranks) = place(app, right);
            let words = teachable(app);
            for w in words.iter().filter(|w| w.rank < result.frontier_rank) {
                let state = card(app, w.word_id).map(|(_, state)| state);
                assert_eq!(state, Some(2), "{} (rank {}) is below the cut at {} but not known", w.lemma, w.rank, result.frontier_rank);
            }
            let below = words.iter().filter(|w| w.rank < result.frontier_rank).count() as i64;
            assert_eq!((result.words_marked_known, count(app, "cards")), (below, below), "{ranks:?}");
            assert_eq!(profile_get(app.state()).words_known, below);

            // New words start right where the known ones end: with one of the
            // next 40, which is how far a session looks for one that has a
            // sentence they can read, or for a noun.
            let next: Vec<i64> = words.iter().filter(|w| w.rank >= result.frontier_rank).take(40).map(|w| w.word_id).collect();
            let start = session_start(app.state(), SessionKind::Standard);
            let Round::NewWord { word, .. } = &start.rounds[0] else { panic!("first round is an intro") };
            assert!(next.contains(&word.word_id), "cut at {}, and {} (rank {}) is taught first", result.frontier_rank, word.lemma, word.rank);
        });
    }
}

#[test]
fn a_guess_level_placement_marks_nothing() {
    // nothing right; as many right as a guesser gets, at the start or in
    // between; and the quiz skipped altogether
    let answer_sets: [Option<Right>; 4] = [Some(|_| false), Some(|nth| nth < 3), Some(|nth| matches!(nth, 1 | 3)), None];
    for right in answer_sets {
        with_app(move |app| {
            let result = match right {
                Some(right) => place(app, right).0,
                None => placement_submit(app.state(), vec![], false).unwrap(),
            };
            assert_eq!((result.frontier_rank, result.words_marked_known), (1, 0));
            assert_eq!(count(app, "cards"), 0);
            assert!(placement_status(app.state()).is_some(), "the quiz would be offered again");
            // so the first word taught is the commonest of all
            let commonest = teachable(app).remove(0);
            let start = session_start(app.state(), SessionKind::Standard);
            assert_eq!(new_word_ids(&start).first(), Some(&commonest.word_id), "{}", commonest.lemma);
        });
    }
}

#[test]
fn placement_answers_are_taken_by_word_not_by_position() {
    with_app(|app| {
        let words: Vec<_> = placement_start(app.state()).items.into_iter().map(|item| item.word_id).collect();
        let right = |nth: usize| PlacementAnswer { word_id: words[nth], correct: true };
        let wrong = |nth: usize| PlacementAnswer { word_id: words[nth], correct: false };
        // Sent hardest first; with an id that is no word; and with the
        // easiest word answered twice, where the first answer is the one
        // that counts.
        let orphan = orphan_ids(app, 1)[0];
        let answers = vec![right(3), PlacementAnswer { word_id: orphan, correct: true }, wrong(1), right(0), right(2), wrong(0)];
        let result = placement_submit(app.state(), answers, false).unwrap();
        // by rank: right, wrong, right, right. One miss, so the hardest right
        // answer doesn't count, and the cut is just past the one before it.
        let rank = app.state().content.lock().unwrap().word(words[2]).unwrap().rank;
        assert_eq!(result.frontier_rank, rank + 1);
    });
}

#[test]
fn placement_runs_once_and_never_touches_met_words() {
    with_app(|app| {
        // the commonest word of all, so below any cut; the player has just met it
        let met = teachable(app)[0].word_id;
        user(app, |conn| deck::introduce(conn, met)).unwrap();
        assert_eq!(card(app, met), Some((0.0, 1)));

        let (first, _) = place(app, |_| true);
        assert!(first.words_marked_known > 100);
        assert_eq!(card(app, met), Some((0.0, 1)), "placement overwrote a card the player already had");
        let cards = count(app, "cards");
        assert_eq!(cards, first.words_marked_known + 1);

        // sent again, with other answers: the first result stands
        let (again, _) = place(app, |nth| nth < 5);
        assert_eq!((again.frontier_rank, again.words_marked_known), (first.frontier_rank, first.words_marked_known));
        assert_eq!(count(app, "cards"), cards);
        assert_eq!(placement_status(app.state()).map(|p| p.frontier_rank), Some(first.frontier_rank));
    });
}

/// The quiz that Tilde had until January 2027 took nearly anybody to know
/// 1,794 words. Whoever takes the new one gets back those that they don't.
#[test]
fn placement_can_be_taken_again() {
    with_app(|app| {
        let words = teachable(app);
        let (high, _) = place(app, |_| true);
        assert_eq!((high.frontier_rank, high.words_new_again), (5_000, 0));
        // they have answered about one of those words since, got another one
        // wrong, and typed in a third themselves
        let [answered, missed, typed] = [1_000, 1_001, 1_002].map(|nth| words[nth].word_id);
        user(app, |conn| {
            deck::grade(conn, deck::Subject::Word(answered), 3, None).unwrap();
            deck::grade(conn, deck::Subject::Word(missed), 1, None).unwrap();
            conn.execute("INSERT INTO own(word_id, es, added_ts) VALUES (?1, 'x', 0)", [typed]).unwrap();
        });
        let theirs = [answered, missed, typed].map(|word| card(app, word));

        let (low, ranks) = take_the_quiz(app, |nth| nth < 8, true);
        // eight right and then three misses
        assert_eq!(low.frontier_rank, ranks[4] + 1);
        assert_eq!([answered, missed, typed].map(|word| card(app, word)), theirs, "their own answers count for more than the quiz");
        let below = words.iter().filter(|w| w.rank < low.frontier_rank).count() as i64;
        assert_eq!((low.words_marked_known, low.words_marked_known + low.words_new_again + 3), (below, high.words_marked_known));
        assert_eq!(count(app, "cards"), below + 3);
        assert_eq!(placement_status(app.state()).unwrap().frontier_rank, low.frontier_rank);
        // and those are what they are taught next
        let first = new_word_ids(&session_start(app.state(), SessionKind::Standard))[0];
        assert!(words.iter().filter(|w| w.rank >= low.frontier_rank).take(40).any(|w| w.word_id == first));

        // a third time, with more right: the words in between are known again
        let (middle, _) = take_the_quiz(app, |nth| nth < 12, true);
        assert!(middle.frontier_rank > low.frontier_rank && middle.words_new_again == 0);
        let below = words.iter().filter(|w| w.rank < middle.frontier_rank && ![answered, missed, typed].contains(&w.word_id)).count() as i64;
        assert_eq!(middle.words_marked_known, below);
    });
}

#[test]
fn a_placement_from_an_older_tilde_still_counts() {
    with_app(|app| {
        let old = r#"{"frontierRank":1800,"wordsMarkedKnown":1794,"cefrEstimate":"B2"}"#;
        user(app, |conn| db::set_setting(conn, "placement", old)).unwrap();
        let result = placement_status(app.state()).expect("the quiz would be asked for again");
        assert_eq!((result.frontier_rank, result.words_marked_known, result.words_new_again), (1800, 1794, 0));
    });
}

/// Every known word due on the same day, half a year away: what the placement
/// quiz left behind until January 2027.
fn an_old_placement(conn: &Connection, words: &[i64]) {
    for word in words {
        conn.execute(
            "INSERT INTO cards(word_id, stability, difficulty, due_ts, last_review_ts, reps, lapses, state) VALUES (?1, 120, 4.5, ?2, ?3, 3, 0, 2)",
            rusqlite::params![word, day::in_days(180), deck::now()],
        )
        .unwrap();
    }
}

/// How many words fall due on each of the next days, from tomorrow on.
fn due_on_each_day(app: &TestApp, days: i64) -> Vec<i64> {
    let by = |day| user(app, |conn| conn.query_row("SELECT COUNT(*) FROM cards WHERE due_ts <= ?1", [day::in_days(day)], |r| r.get::<_, i64>(0)).unwrap());
    (1..=days).map(|day| by(day) - by(day - 1)).collect()
}

#[test]
fn words_known_from_an_older_placement_no_longer_fall_due_on_one_day() {
    with_app(|app| {
        let words: Vec<i64> = teachable(app)[..1_794].iter().map(|w| w.word_id).collect();
        // Forty more were marked in Explorar on another day. One of the many
        // has been answered since, and one missed.
        let marked: Vec<i64> = teachable(app)[2_000..2_040].iter().map(|w| w.word_id).collect();
        user(app, |conn| {
            an_old_placement(conn, &words);
            marked.iter().try_for_each(|word| deck::mark_known_until(conn, *word, day::in_days(170))).unwrap();
            deck::grade(conn, deck::Subject::Word(words[0]), 3, None).unwrap();
            deck::grade(conn, deck::Subject::Word(words[1]), 1, None).unwrap();
        });
        let due = |word: i64| user(app, |conn| conn.query_row("SELECT due_ts FROM cards WHERE word_id = ?1", [word], |r| r.get::<_, f64>(0)).unwrap());
        let answered = [words[0], words[1], marked[0]].map(due);

        let backup = backup_export(app.state()).unwrap();
        let mut conn = app.state().user.lock().unwrap();
        super::settle(&mut conn, &app.state().content.lock().unwrap());
        drop(conn);
        let days = due_on_each_day(app, 700);
        assert!((40..=43).contains(&days[169]), "a few together may stay so: {}", days[169]);
        assert!(days.iter().enumerate().all(|(day, due)| day == 169 || *due <= 4), "{days:?}");
        assert_eq!([words[0], words[1], marked[0]].map(due), answered, "what they have answered about keeps its day");
        // the rarest, which they are the least likely to know, in a week
        assert_eq!(due(words[1_793]), day::in_days(7));
        assert!(due(words[2]) > day::in_days(500));
        assert_eq!(profile_get(app.state()).words_known, 1_794 + 40 - 1, "all of them are still known");

        // a second time there is nothing left to do
        let content = app.state().content.lock().unwrap();
        assert_eq!(user(app, |conn| session::spread_out(conn, &content)).unwrap(), 0);
        drop(content);
        assert_eq!(due_on_each_day(app, 700), days);

        // and a backup from before is spread out as well
        backup_restore(app.state(), backup).unwrap();
        assert_eq!(due_on_each_day(app, 700), days);
    });
}

#[test]
fn placement_does_not_award_learning_badges() {
    with_app(|app| {
        let (result, _) = place(app, |_| true);
        assert!(result.words_marked_known >= 1000, "{}", result.words_marked_known);
        let start = session_start(app.state(), SessionKind::Standard);
        answer(app, &start, first_quiz(&start), true);
        let summary = session_finish(app.state(), start.session_id);
        let learning: Vec<&str> = ids(&summary.new_badges).into_iter().filter(|id| id.starts_with("words-")).collect();
        assert!(learning.is_empty(), "words the quiz took as known were counted as learned: {learning:?}");
        assert!(earned(app).iter().all(|id| !id.starts_with("words-")));
    });
}

#[test]
fn a_session_asks_about_each_word_once() {
    with_app(|app| {
        let words: Vec<i64> = teachable(app)[..90].iter().map(|w| w.word_id).collect();
        // Thirty are due, and the others soon. Answered by day 0, so all of
        // them have stuck, or not, by chance of the round.
        insert_cards(app, &words[..30], 2, 0);
        insert_cards(app, &words[30..], 2, day::in_days(3) as i64);
        for kind in [SessionKind::Quick, SessionKind::Standard, SessionKind::Deep, SessionKind::Standard, SessionKind::Deep] {
            let start = session_start(app.state(), kind);
            // articles, verb forms and set phrases are learned apart from the
            // words: "tener que" is filed under "tener", and is no question
            // about it
            let about_words = start.rounds.iter().filter(|r| {
                !matches!(
                    r,
                    Round::Article { .. } | Round::Conjugation { .. } | Round::Choice { phrase: Some(_), .. } | Round::Cloze { phrase: Some(_), .. }
                )
            });
            let mut times: HashMap<i64, usize> = HashMap::new();
            about_words.flat_map(quizzed).for_each(|word| *times.entry(word).or_default() += 1);
            for word in new_word_ids(&start) {
                // on its card, and once more at the end
                assert!(times.remove(&word).unwrap() <= 2, "{kind:?}");
            }
            let twice: Vec<_> = times.iter().filter(|(_, times)| **times > 1).collect();
            assert!(twice.is_empty(), "{kind:?} asked about these more than once: {twice:?}");
            assert!(times.len() >= 8, "{kind:?}: {}", times.len());
        }
    });
}

#[test]
fn a_word_that_was_asked_three_times_today_is_left_alone_unless_it_was_missed() {
    with_app(|app| {
        let words: Vec<i64> = teachable(app)[..60].iter().map(|w| w.word_id).collect();
        insert_cards(app, &words, 2, day::in_days(3) as i64);
        // the first twenty have come up all evening; one of them was missed,
        // and is due again
        user(app, |conn| {
            for word in &words[..20] {
                for _ in 0..3 {
                    conn.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, ?2, 3)", [*word, deck::now() as i64]).unwrap();
                }
            }
            conn.execute("UPDATE cards SET due_ts = 0 WHERE word_id = ?1", [words[7]]).unwrap();
        });
        let mut asked: HashSet<i64> = HashSet::new();
        for _ in 0..4 {
            let start = session_start(app.state(), SessionKind::Deep);
            let games = start.rounds.iter().filter(|r| !matches!(r, Round::Article { .. } | Round::Conjugation { .. }));
            asked.extend(games.flat_map(quizzed));
        }
        let again: Vec<&i64> = words[..20].iter().filter(|word| asked.contains(word)).collect();
        assert_eq!(again, [&words[7]]);
        assert!(words[20..].iter().filter(|word| asked.contains(word)).count() > 10, "{asked:?}");
    });
}

#[test]
fn learning_badges_count_answered_words() {
    with_app(|app| {
        let fifty: Vec<i64> = teachable(app)[..50].iter().map(|w| w.word_id).collect();
        insert_cards(app, &fifty, 2, i64::MAX);
        assert_eq!(profile_get(app.state()).words_known, 50);
        // a session that answers nothing about them
        let finish = |app: &TestApp| {
            let start = session_start(app.state(), SessionKind::Standard);
            let intro = start.rounds.iter().position(|r| matches!(r, Round::NewWord { .. })).unwrap();
            answer(app, &start, intro, true);
            session_finish(app.state(), start.session_id)
        };
        // known, but never answered here (marked known, or taken as known by placement)
        assert!(!ids(&finish(app).new_badges).contains(&"words-50"));

        user(app, |conn| {
            for id in &fifty[..49] {
                conn.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, 0, 3)", [id]).unwrap();
            }
        });
        assert!(!ids(&finish(app).new_badges).contains(&"words-50"), "49 words learned");
        // several answers to one word are still one word
        user(app, |conn| {
            conn.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, 0, 3), (?1, 1, 3), (?2, 0, 3)", [fifty[0], fifty[49]])
        })
        .unwrap();
        let badges = finish(app).new_badges;
        assert!(ids(&badges).contains(&"words-50"), "{:?}", ids(&badges));
        assert!(!ids(&badges).contains(&"words-200"));
    });
}

#[test]
fn marking_an_introduced_word_known_survives_a_correct_answer() {
    with_app(|app| {
        let word = teachable(app)[0].word_id;
        user(app, |conn| deck::introduce(conn, word)).unwrap();
        word_mark_known(app.state(), word).unwrap();
        assert_eq!(profile_get(app.state()).words_known, 1);

        user(app, |conn| deck::grade(conn, deck::Subject::Word(word), 3, None)).unwrap();
        let (stability, state) = card(app, word).unwrap();
        assert!(stability >= 120.0 && state == 2, "one right answer took a known word back to stability {stability}, state {state}");
        assert_eq!(profile_get(app.state()).words_known, 1);
    });
}

#[test]
fn cards_broken_by_the_old_mark_known_are_respected() {
    with_app(|app| {
        let word = teachable(app)[0].word_id;
        // what "mark as known" on an introduced word used to leave behind
        user(app, |conn| {
            conn.execute(
                "INSERT INTO cards(word_id, stability, difficulty, due_ts, last_review_ts, reps, lapses, state)
                 VALUES (?1, 120.0, 5.0, ?2, NULL, 0, 0, 2)",
                rusqlite::params![word, deck::now() + 180.0 * 86400.0],
            )
        })
        .unwrap();
        user(app, |conn| deck::grade(conn, deck::Subject::Word(word), 3, None)).unwrap();
        let (stability, _) = card(app, word).unwrap();
        assert!(stability >= 120.0, "graded as if never seen: stability {stability}");
        assert_eq!(profile_get(app.state()).words_known, 1);
    });
}

#[test]
fn marking_known_never_weakens_a_card() {
    with_app(|app| {
        let word = teachable(app)[0].word_id;
        let due = deck::now() + 900.0 * 86400.0;
        user(app, |conn| {
            conn.execute(
                "INSERT INTO cards(word_id, stability, difficulty, due_ts, last_review_ts, reps, lapses, state)
                 VALUES (?1, 400.0, 2.5, ?2, 5, 9, 1, 2)",
                rusqlite::params![word, due],
            )
        })
        .unwrap();
        word_mark_known(app.state(), word).unwrap();
        let row: (f64, f64, f64, i64, i64) = user(app, |conn| {
            conn.query_row("SELECT stability, difficulty, due_ts, reps, lapses FROM cards WHERE word_id = ?1", [word], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })
        })
        .unwrap();
        assert_eq!(row, (400.0, 2.5, due, 9, 1));

        // and a word only just introduced gets the whole of a known card
        let fresh = teachable(app)[1].word_id;
        user(app, |conn| deck::introduce(conn, fresh)).unwrap();
        word_mark_known(app.state(), fresh).unwrap();
        let row: (f64, f64, i64, bool) = user(app, |conn| {
            conn.query_row(
                "SELECT stability, difficulty, state, last_review_ts IS NOT NULL AND due_ts > ?2 FROM cards WHERE word_id = ?1",
                rusqlite::params![fresh, deck::now() + 178.0 * 86400.0],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
        })
        .unwrap();
        assert_eq!(row, (365.0, 4.5, 2, true));
    });
}

#[test]
fn a_word_due_tomorrow_is_a_whole_day_away() {
    with_app(|app| {
        let word = teachable(app)[0].word_id;
        let days = || word_detail(app.state(), word).unwrap().card.unwrap().due_in_days;
        user(app, |conn| deck::introduce(conn, word)).unwrap();
        user(app, |conn| conn.execute("UPDATE cards SET due_ts = ?1", [day::in_days(1)])).unwrap();
        // whatever the time is now: some hours at night, more than a day never
        assert_eq!(days(), 1.0);
        user(app, |conn| conn.execute("UPDATE cards SET due_ts = 0", [])).unwrap();
        assert_eq!(days(), 0.0);
    });
}

#[test]
fn explore_and_home_agree_on_known() {
    with_app(|app| {
        let casa = word_search(app.state(), "casa".into(), 1)[0].word_id;
        let in_explore = |app: &TestApp| {
            let hit = word_search(app.state(), "casa".into(), 1).remove(0);
            assert_eq!(word_detail(app.state(), casa).unwrap().word.known, hit.known);
            hit.known
        };
        // met, and answered right once: learning it, not known yet
        user(app, |conn| deck::introduce(conn, casa).and_then(|()| deck::grade(conn, deck::Subject::Word(casa), 3, None))).unwrap();
        assert_eq!(card(app, casa).map(|(_, state)| state), Some(2));
        assert_eq!((in_explore(app), profile_get(app.state()).words_known), (false, 0));

        word_mark_known(app.state(), casa).unwrap();
        assert_eq!((in_explore(app), profile_get(app.state()).words_known), (true, 1));
    });
}

#[test]
fn a_beginner_session_quizzes_only_words_it_introduced() {
    for (kind, intros, has_match) in [(SessionKind::Quick, 4, false), (SessionKind::Standard, 6, true), (SessionKind::Deep, 12, true)] {
        with_app(move |app| {
            let start = session_start(app.state(), kind);
            let mut met = HashSet::new();
            for (i, round) in start.rounds.iter().enumerate() {
                if let Round::NewWord { word, .. } = round {
                    met.insert(word.word_id);
                    // its first quiz comes straight after
                    assert_eq!(quizzed(&start.rounds[i + 1]), [word.word_id]);
                }
                for word_id in quizzed(round) {
                    assert!(met.contains(&word_id), "{kind:?}: round {i} asks about a word never shown: {round:?}");
                }
            }
            assert_eq!(met.len(), intros, "{kind:?}");
            assert_eq!(start.rounds.iter().any(|r| matches!(r, Round::Match { .. })), has_match, "{kind:?}");
            // every word introduced is played with at least once more
            for word_id in &met {
                let asked = start.rounds.iter().filter(|r| quizzed(r).contains(word_id)).count();
                assert!(asked >= 2, "{kind:?}: word {word_id} asked {asked} time(s)");
            }
        });
    }
}

#[test]
fn sidecar_quizzes_only_words_already_met() {
    with_app(|app| {
        // no intro cards next to a film, so with no words yet there is nothing to ask
        let empty = session_start(app.state(), SessionKind::Sidecar);
        assert!(empty.rounds.is_empty());
        // and the empty session finishes cleanly, earning nothing
        assert!(session_finish(app.state(), empty.session_id).new_badges.is_empty());
        assert_eq!(count(app, "events"), 0);

        let five: Vec<i64> = teachable(app)[..5].iter().map(|w| w.word_id).collect();
        user(app, |conn| five.iter().try_for_each(|id| deck::introduce(conn, *id))).unwrap();
        let start = session_start(app.state(), SessionKind::Sidecar);
        let mut asked: Vec<i64> = start.rounds.iter().flat_map(quizzed).collect();
        asked.sort();
        let mut expected = five.clone();
        expected.sort();
        assert_eq!(asked, expected, "{:?}", start.rounds);
    });
}

#[test]
fn an_intro_card_can_be_answered_i_already_know_it() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let lemma = |i: usize| match &start.rounds[i] {
            Round::NewWord { word, .. } => (word.word_id, word.lemma.clone()),
            other => panic!("round {i} is not an intro: {other:?}"),
        };
        let (known_id, known_lemma) = lemma(0);
        let (new_id, new_lemma) = lemma(2);
        // "Ya me la sé" on the first card, "¡Lo tengo!" on the second
        let feedback = submit(app, &start, 0, true, 1000, Some(4)).unwrap();
        assert_eq!((feedback.xp_gained, feedback.combo), (0, 0));
        submit(app, &start, 2, true, 1000, None).unwrap();
        assert_eq!(card(app, known_id), Some((365.0, 2)));
        assert_eq!(card(app, new_id), Some((0.0, 1)));
        assert!(word_detail(app.state(), known_id).unwrap().word.known);

        // its quiz still comes, and a right answer leaves it known
        answer(app, &start, 1, true);
        assert!(card(app, known_id).unwrap().0 >= 365.0);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(summary.new_words, vec![new_lemma], "{known_lemma} was listed as a new word");
        assert_eq!(profile_get(app.state()).words_known, 1);
        // and it is not offered as new again
        assert!(!new_word_ids(&session_start(app.state(), SessionKind::Standard)).contains(&known_id));
    });
}

#[test]
fn minutes_count_active_time_capped_per_round() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        // the window sat on one round for an hour; the next took a second
        submit(app, &start, 0, true, 3_600_000, None).unwrap();
        submit(app, &start, 1, true, 1000, None).unwrap();
        // a clock that went backwards adds nothing, and takes nothing away
        submit(app, &start, 2, true, -5000, None).unwrap();
        // a second submit of an answered round isn't more time played
        submit(app, &start, 1, true, 60_000, None).unwrap();
        let duration_s = |app: &TestApp| -> i64 {
            user(app, |conn| conn.query_row("SELECT SUM(duration_s) FROM events", [], |r| r.get(0))).unwrap()
        };
        assert_eq!(duration_s(app), 121);

        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(summary.minutes, 121.0 / 60.0);
        assert_eq!(duration_s(app), 121);
        assert_eq!(profile_get(app.state()).minutes_total, 2);
    });
}

#[test]
fn summary_and_home_count_the_same_seconds() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        for index in 0..5 {
            submit(app, &start, index, true, 61_000, None).unwrap();
        }
        // 999 ms more is not another second, here or there
        submit(app, &start, 5, true, 999, None).unwrap();
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(summary.minutes, 305.0 / 60.0);
        assert_eq!(summary.minutes.floor() as i64, profile_get(app.state()).minutes_total);
        assert_eq!(profile_get(app.state()).minutes_total, 5);
    });
}

#[test]
fn intro_cards_are_not_answers() {
    with_app(|app| {
        // every intro seen, every question missed
        let start = session_start(app.state(), SessionKind::Standard);
        let mut questions = 0;
        for (i, round) in start.rounds.iter().enumerate() {
            let intro = matches!(round, Round::NewWord { .. });
            questions += i64::from(!intro);
            assert_eq!(answer(app, &start, i, intro).combo, 0, "round {i}");
        }
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.correct, summary.best_combo), (questions, 0, 0));
        assert_eq!(summary.accuracy, 0.0);
        assert_eq!(summary.new_words.len() as i64, start.rounds.len() as i64 - questions);
    });
    with_app(|app| {
        // an intro between two right answers doesn't break the run, whatever
        // the card reports
        let start = session_start(app.state(), SessionKind::Quick);
        let combos: Vec<i32> = (0..4).map(|i| answer(app, &start, i, i != 2).combo).collect();
        assert_eq!(combos, [0, 1, 1, 2], "{:?}", &start.rounds[..4]);
        // Four intros and their four questions, all right: four answers, and
        // "a session without a single miss" asks for five.
        for i in 4..8 {
            answer(app, &start, i, true);
        }
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.correct, summary.best_combo, summary.accuracy), (4, 4, 4, 1.0));
        assert!(!ids(&summary.new_badges).contains(&"perfect-session"), "{:?}", ids(&summary.new_badges));
    });
}

#[test]
fn an_abandoned_session_is_dropped_when_a_new_one_starts() {
    with_app(|app| {
        let live = |app: &TestApp| {
            let mut ids: Vec<i64> = app.state().sessions.lock().unwrap().keys().copied().collect();
            ids.sort();
            ids
        };
        let abandoned = session_start(app.state(), SessionKind::Standard);
        answer(app, &abandoned, 0, true);
        // a long session still being played: started long ago, answered just now
        let long = session_start(app.state(), SessionKind::Deep);
        assert_eq!(live(app), [abandoned.session_id, long.session_id]);
        app.state().sessions.lock().unwrap().get_mut(&abandoned.session_id).unwrap().last_active -= 7.0 * 3600.0;

        let next = session_start(app.state(), SessionKind::Quick);
        assert_eq!(live(app), [long.session_id, next.session_id]);
        // what the abandoned one earned was saved as it went
        assert_eq!(profile_get(app.state()).sessions_total, 1);
        // answering it now is like answering any session that is gone
        assert_eq!(try_answer(app, &abandoned, 1, true).unwrap_err(), session_gone());

        // an answer keeps a session alive however long ago it started
        app.state().sessions.lock().unwrap().get_mut(&long.session_id).unwrap().last_active -= 5.9 * 3600.0;
        answer(app, &long, 0, true);
        app.state().sessions.lock().unwrap().get_mut(&long.session_id).unwrap().last_active -= 5.9 * 3600.0;
        let third = session_start(app.state(), SessionKind::Quick);
        assert_eq!(live(app), [long.session_id, next.session_id, third.session_id]);
    });
}

// --- the first-session badge ---------------------------------------------------

#[test]
fn placement_awards_no_badge() {
    with_app(|app| {
        place(app, |_| true);
        assert!(earned(app).is_empty(), "{:?}", earned(app));
    });
}

#[test]
fn first_session_badge_comes_with_the_first_finished_session() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Quick);
        // the first new word's card, then the first question about it
        for index in 0..=first_quiz(&start) {
            let feedback = answer(app, &start, index, true);
            assert!(feedback.new_badges.is_empty(), "{:?}", ids(&feedback.new_badges));
        }
        assert!(earned(app).is_empty(), "awarded before the session was finished");
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(ids(&summary.new_badges), ["first-session"]);
        assert_eq!(earned(app), ["first-session"]);

        let second = session_start(app.state(), SessionKind::Quick);
        for index in 0..=first_quiz(&second) {
            answer(app, &second, index, true);
        }
        assert!(session_finish(app.state(), second.session_id).new_badges.is_empty());
    });
}

#[test]
fn finishing_an_untouched_session_awards_nothing_and_writes_no_backup() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        let summary = session_finish(app.state(), start.session_id);
        assert!(summary.new_badges.is_empty(), "{:?}", ids(&summary.new_badges));
        assert_eq!((summary.rounds, summary.xp, summary.minutes), (0, 0, 0.0));
        assert!(earned(app).is_empty());
        assert!(backup_folder(app.state()).backups.is_empty());
        assert_eq!(profile_get(app.state()).sessions_total, 0);
    });
}

#[test]
fn intro_cards_alone_are_backed_up_but_are_not_a_session_finished() {
    with_app(|app| {
        // Every new word looked at and no question answered. The words are in
        // the deck now, so there is something to back up...
        let start = session_start(app.state(), SessionKind::Standard);
        let intros: Vec<usize> = (0..start.rounds.len()).filter(|i| matches!(start.rounds[*i], Round::NewWord { .. })).collect();
        assert!(!intros.is_empty());
        for index in &intros {
            answer(app, &start, *index, true);
        }
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(count(app, "cards"), intros.len() as i64);
        assert_eq!(backups_of_kind(app, "auto").len(), 1);
        // ...but a summary of no rounds is not "Termina tu primera sesión"
        assert_eq!(summary.rounds, 0);
        assert!(summary.new_badges.is_empty(), "{:?}", ids(&summary.new_badges));
        assert!(earned(app).is_empty());

        // one answer makes it a session, right or wrong
        let start = session_start(app.state(), SessionKind::Standard);
        let quiz = first_quiz(&start);
        for index in 0..quiz {
            answer(app, &start, index, true);
        }
        answer(app, &start, quiz, false);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.correct), (1, 0));
        assert_eq!(ids(&summary.new_badges), ["first-session"]);
    });
}

// --- cards whose word has left the dictionary ----------------------------------

#[test]
fn committed_content_matches_the_word_id_registry() {
    // Progress is keyed by word id, and the registry is what keeps a word's
    // id the same from one build of the dictionary to the next. A dictionary
    // committed without its registry (or a registry edited by hand) would
    // let the next build hand those ids to other words.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tilde-pipeline/curation/word_ids.tsv");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut registered: HashMap<&str, i64> = HashMap::new();
    let mut used = HashSet::new();
    for line in text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (lemma, id) = line.split_once('\t').unwrap_or_else(|| panic!("no tab in {line:?}"));
        // a renamed word has its former lemma behind the id
        let id = id.split('\t').next().unwrap_or(id);
        let id: i64 = id.parse().unwrap_or_else(|_| panic!("bad id in {line:?}"));
        assert!(registered.insert(lemma, id).is_none(), "{lemma} is registered twice");
        assert!(used.insert(id), "id {id} is registered twice");
    }
    let content = ContentDb::open(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap();
    let mut stmt = content.conn.prepare("SELECT lemma, id FROM words").unwrap();
    let words: Vec<(String, i64)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().collect::<rusqlite::Result<_>>().unwrap();
    assert!(!words.is_empty());
    let mut wrong = words.iter().filter(|(lemma, id)| registered.get(lemma.as_str()) != Some(id));
    // by id only: this is no place to print a word list
    assert_eq!(wrong.next().map(|(_, id)| id), None, "a word's id in content.db is not its id in word_ids.tsv");
}

#[test]
fn orphan_cards_do_not_take_review_slots() {
    with_app(|app| {
        // more of them than a review session has rounds, all due before the real one
        insert_cards(app, &orphan_ids(app, 25), 2, 0);
        let real = teachable(app)[0].word_id;
        insert_cards(app, &[real], 2, 1);

        let start = session_start(app.state(), SessionKind::ReviewOnly);
        let asked: Vec<i64> = start.rounds.iter().flat_map(quizzed).collect();
        assert_eq!(asked, [real]);
        assert!(matches!(start.rounds[0], Round::ReviewCard { .. }));
        // a mixed session's review cards, and the sidecar's words
        for kind in [SessionKind::Standard, SessionKind::Sidecar] {
            let start = session_start(app.state(), kind);
            assert!(start.rounds.iter().flat_map(quizzed).any(|id| id == real), "{kind:?}");
        }
        assert_eq!(count(app, "cards"), 26, "the dormant cards are kept");
    });
}

#[test]
fn orphan_learning_cards_do_not_push_out_learning_words() {
    with_app(|app| {
        // more than a session looks at, all ahead of the real ones in due order
        insert_cards(app, &orphan_ids(app, 60), 1, 0);
        let real: Vec<i64> = teachable(app)[..2].iter().map(|w| w.word_id).collect();
        user(app, |conn| real.iter().try_for_each(|id| deck::introduce(conn, *id))).unwrap();

        let start = session_start(app.state(), SessionKind::Standard);
        let new = new_word_ids(&start);
        let played: HashSet<i64> = start.rounds.iter().flat_map(quizzed).collect();
        for id in &real {
            assert!(played.contains(id), "a word in the deck wasn't asked about: {id}");
        }
        // the session is about those and its own new words, and no others
        let expected: HashSet<i64> = real.iter().chain(&new).copied().collect();
        assert_eq!(played, expected);
        // Two words in the deck are not sixty-two: there are still too few to
        // fill the games, so the session brings extra new words, as Home says.
        assert_eq!(new.len(), 6);
        assert_eq!(profile_get(app.state()).new_words_by_kind.get("standard"), Some(&6));
    });
}

#[test]
fn orphan_cards_are_not_counted() {
    with_app(|app| {
        let real: Vec<i64> = teachable(app)[..3].iter().map(|w| w.word_id).collect();
        insert_cards(app, &real, 2, 0);
        let numbers = |app: &TestApp| {
            let p = profile_get(app.state());
            (p.reviews_due, p.words_learning, p.words_known)
        };
        let before = numbers(app);
        assert_eq!(before, (3, 3, 3));

        // enough to earn a badge, were they counted
        let orphans = orphan_ids(app, 130);
        insert_cards(app, &orphans, 2, 0);
        user(app, |conn| {
            for id in &orphans {
                conn.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, 0, 3)", [id]).unwrap();
            }
        });
        assert_eq!(numbers(app), before);

        let start = session_start(app.state(), SessionKind::Standard);
        // a new word's card and the question that follows it
        let intro = start.rounds.iter().position(|r| matches!(r, Round::NewWord { .. })).unwrap();
        assert!(matches!(start.rounds[intro + 1], Round::Choice { .. }));
        answer(app, &start, intro, true);
        answer(app, &start, intro + 1, true);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!(ids(&summary.new_badges), ["first-session"]);
        // the stats chart's count, saved with the session
        let meta: String = user(app, |conn| conn.query_row("SELECT meta FROM events", [], |r| r.get(0))).unwrap();
        assert_eq!(serde_json::from_str::<EventMeta>(&meta).unwrap().words_known, 3);
        // and none was handed to placement as a word already met... nor lost
        assert_eq!(user(app, deck::card_ids).len(), 3 + 130 + 1);
    });
}

#[test]
fn marking_an_unknown_word_known_does_nothing() {
    with_app(|app| {
        let orphans = orphan_ids(app, 2);
        word_mark_known(app.state(), orphans[0]).unwrap();
        assert_eq!(count(app, "cards"), 0, "a card was made for a word that doesn't exist");

        // a dormant card isn't deleted by id either: its word may come back
        insert_cards(app, &orphans[1..], 2, 0);
        word_reset(app.state(), orphans[1]).unwrap();
        assert_eq!(card(app, orphans[1]), Some((100.0, 2)));
        assert!(word_detail(app.state(), orphans[1]).is_none());

        // real words are marked and reset as ever
        let real = teachable(app)[0].word_id;
        word_mark_known(app.state(), real).unwrap();
        assert_eq!(card(app, real), Some((365.0, 2)));
        word_reset(app.state(), real).unwrap();
        assert_eq!(card(app, real), None);
    });
}

#[test]
fn adding_a_sentence_adds_only_words_the_dictionary_has_today() {
    with_app(|app| {
        let frase = word_id(app, "frase");
        let orphan = orphan_ids(app, 1)[0];
        // As mined when the dictionary still had the orphan's word. That
        // link is not read back: the sentence is matched again, and matching
        // gives only words of today's dictionary (content.rs,
        // `a_written_form_links_to_one_word`), so there is nothing to skip.
        // This fails if cards are ever made from the stored ids unchecked.
        user(app, |conn| {
            conn.execute_batch(&format!(
                "INSERT INTO mined(id, es, created_at) VALUES (7, 'Una frase de antes.', 0);
                 INSERT INTO mined_words(mined_id, word_id) VALUES (7, {frase}), (7, {orphan});"
            ))
        })
        .unwrap();
        sentence_add_to_deck(app.state(), 7).unwrap();
        assert_eq!(card(app, frase), Some((0.0, 1)));
        assert_eq!(card(app, orphan), None, "a card was made for a word that doesn't exist");
        assert_eq!(count(app, "cards"), 1);
        assert!(sentences_list(app.state(), None, None).sentences[0].in_deck);

        // a sentence that is no longer there adds nothing
        sentence_add_to_deck(app.state(), 8).unwrap();
        assert_eq!(count(app, "cards"), 1);
    });
}

// --- one word per written form ---

/// The id of the word with exactly this lemma.
fn word_id(app: &TestApp, lemma: &str) -> i64 {
    let state = app.state();
    let ids = state.content.lock().unwrap().word_ids_by_lemma(lemma);
    *ids.first().unwrap_or_else(|| panic!("no word {lemma}"))
}

#[test]
fn adding_a_sentence_to_the_deck_cards_the_words_it_says() {
    let srt = "1\n00:00:01,000 --> 00:00:03,000\nNo lo sé, pero creo que salió.\n";
    with_app(move |app| {
        let report = mine(app, "test.srt", srt);
        assert_eq!(report.sentences_added, 1);
        // "creo" is also a form of "crear", and "sé" of "ser": the film said
        // neither, and the import doesn't count them
        let mut counted: Vec<&str> = report.top_words.iter().map(|w| w.lemma.as_str()).collect();
        counted.sort();
        assert_eq!(counted, ["creer", "saber", "salir"]);
        assert_eq!(report.words_matched, 3);
        assert_eq!(count(app, "mined_words"), 3);

        let sentence = sentences_list(app.state(), None, None).sentences.remove(0);
        sentence_add_to_deck(app.state(), sentence.id).unwrap();
        for said in ["creer", "saber", "salir"] {
            assert_eq!(card(app, word_id(app, said)), Some((0.0, 1)), "{said}");
        }
        for unsaid in ["crear", "ser"] {
            assert_eq!(card(app, word_id(app, unsaid)), None, "{unsaid} was added to the deck");
        }
        assert_eq!(count(app, "cards"), 3);
    });
}

#[test]
fn adding_a_sentence_imported_by_an_older_version_uses_todays_matching() {
    with_app(|app| {
        // As older versions stored it: a form linked to every word it could
        // belong to ("niños" to "niña" as well), and a verb form missed.
        let linked = ["niño", "niña", "parque"].map(|lemma| word_id(app, lemma));
        user(app, |conn| {
            conn.execute("INSERT INTO mined(id, es, created_at) VALUES (3, 'Mañana vamos al parque con los niños.', 0)", []).unwrap();
            for id in linked {
                conn.execute("INSERT INTO mined_words(mined_id, word_id) VALUES (3, ?1)", [id]).unwrap();
            }
        });
        // A card such a link made back then, reviewed since, and one for a
        // word of this sentence that is already known.
        let (crear, parque) = (word_id(app, "crear"), word_id(app, "parque"));
        insert_cards(app, &[crear, parque], 2, 0);
        sentence_add_to_deck(app.state(), 3).unwrap();

        for said in ["mañana", "ir", "niño"] {
            assert_eq!(card(app, word_id(app, said)), Some((0.0, 1)), "{said}");
        }
        assert_eq!(card(app, word_id(app, "niña")), None, "a sentence about boys put 'niña' in the deck");
        // cards there already are the player's progress: kept as they are,
        // whatever made them
        assert_eq!((card(app, crear), card(app, parque)), (Some((100.0, 2)), Some((100.0, 2))));
        assert_eq!(count(app, "cards"), 5);
        assert!(sentences_list(app.state(), None, None).sentences[0].in_deck);
        // what was stored at import is left as it was
        assert_eq!(count(app, "mined_words"), 3);
    });
}

#[test]
fn adding_a_sentence_that_is_gone_does_not_wait_for_the_dictionary() {
    with_app(|app| {
        let state = app.state();
        // another command has the dictionary: a session being put together, a search
        let dictionary = state.content.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|s| {
            s.spawn(move || tx.send(sentence_add_to_deck(state, 8)));
            let returned = rx.recv_timeout(Duration::from_secs(5));
            drop(dictionary);
            // there is nothing to match, so nothing to read the dictionary for
            assert_eq!(returned, Ok(Ok(())), "a sentence that isn't there was held up by the dictionary");
        });
        assert_eq!(count(app, "cards"), 0);
    });
}

#[test]
fn words_matched_in_one_sentence_are_not_added_for_another() {
    with_app(|app| {
        let frase = word_id(app, "frase");
        // The progress isn't locked while a sentence is matched. Here a
        // backup was restored meanwhile, and the id is another sentence's.
        sql(app, "INSERT INTO mined(id, es, created_at) VALUES (7, 'Otra frase distinta.', 0)");
        user(app, |tx| add_sentence_words(tx, 7, "Una frase de antes.", &[frase])).unwrap();
        assert_eq!(count(app, "cards"), 0, "the words of a sentence that is gone were added");
        assert!(!sentences_list(app.state(), None, None).sentences[0].in_deck);

        // the sentence as it was matched: marked, and its words added
        user(app, |tx| add_sentence_words(tx, 7, "Otra frase distinta.", &[frase])).unwrap();
        assert_eq!(card(app, frase), Some((0.0, 1)));
        assert!(sentences_list(app.state(), None, None).sentences[0].in_deck);
    });
}

// --- stats, Explorar and Frases ---

#[test]
fn stats_days_are_local_and_keep_the_year() {
    use jiff::{civil::datetime, tz};
    let at = |y, mo, d, h, mi| datetime(y, mo, d, h, mi, 0, 0).to_zoned_datetime(TimeZone::UTC).unwrap().timestamp().as_second();
    let labels = |points: &[SeriesPoint]| points.iter().map(|p| p.label.clone()).collect::<Vec<_>>();

    // the same day a year apart is two points, told apart by the year
    let years = words_by_day(&[(at(2025, 10, 5, 12, 0), 40), (at(2026, 10, 5, 12, 0), 90)], &TimeZone::UTC);
    assert_eq!(labels(&years), ["2025-10-05", "2026-10-05"]);

    // 02:30 UTC is already the next day in a Madrid summer (UTC+2): there it
    // is 04:30, and a day starts at 04:00
    let madrid = TimeZone::fixed(tz::offset(2));
    let rows = [
        (at(2026, 10, 5, 12, 0), 10),
        (at(2026, 10, 5, 23, 30), 11),
        (at(2026, 10, 6, 2, 30), 12),
        (at(2026, 10, 6, 9, 0), 15),
    ];
    let days = words_by_day(&rows, &madrid);
    assert_eq!(labels(&days), ["2026-10-05", "2026-10-06"]);
    // each day shows its last count, not its first
    assert_eq!(days.iter().map(|p| p.value).collect::<Vec<_>>(), [11.0, 15.0]);

    // a later moment with an earlier date (clocks put back across the hour a
    // day starts at) doesn't make the chart turn round
    let back = words_by_day(&[(at(2026, 10, 6, 4, 10), 20), (at(2026, 10, 6, 3, 40), 21)], &TimeZone::UTC);
    assert_eq!(labels(&back), ["2026-10-06"]);
    assert_eq!(back[0].value, 21.0);
}

#[test]
fn accuracy_is_unknown_before_any_graded_round() {
    with_app(|app| {
        assert_eq!(stats_get(app.state()).accuracy_all_time, None);
        // an intro card is not an answer
        sql(app, "INSERT INTO round_log(ts, session_id, round_type, correct) VALUES (1, 1, 'new_word', 1)");
        assert_eq!(stats_get(app.state()).accuracy_all_time, None);
        // ...and one wrong answer is 0%, which is not the same as nothing
        sql(app, "INSERT INTO round_log(ts, session_id, round_type, correct) VALUES (2, 1, 'choice', 0)");
        assert_eq!(stats_get(app.state()).accuracy_all_time, Some(0.0));
    });
}

#[test]
fn sentences_list_pages_newest_first_with_a_total() {
    with_app(|app| {
        let mine = |n: i64| {
            sql(app, &format!(
                "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {n})
                 INSERT INTO mined(es, source, created_at) SELECT 'Frase ' || i, 'test.srt', i FROM n"
            ));
        };
        mine(250);
        let ids = |page: &tilde_core::types::SentencePage| page.sentences.iter().map(|s| s.id).collect::<Vec<_>>();
        let mut seen = Vec::new();
        let mut before = None;
        for expected in [151..=250, 51..=150, 1..=50] {
            let page = sentences_list(app.state(), before, None);
            assert_eq!(page.total, 250);
            assert_eq!(ids(&page), expected.rev().collect::<Vec<_>>());
            before = page.sentences.last().map(|s| s.id);
            seen.extend(ids(&page));
        }
        assert_eq!(seen, (1..=250).rev().collect::<Vec<_>>());
        let past_the_end = sentences_list(app.state(), before, None);
        assert!(past_the_end.sentences.is_empty());
        assert_eq!(past_the_end.total, 250);

        // sentences mined between two pages move nothing: the next page
        // still starts right below the last one seen
        mine(300);
        assert_eq!(ids(&sentences_list(app.state(), Some(151), None)), (51..=150).rev().collect::<Vec<_>>());

        // the page size has a floor and a ceiling
        let state = app.state();
        let conn = state.user.lock().unwrap();
        assert_eq!(ids(&mined_page(&conn, None, Some(0))), [550]);
        let all = mined_page(&conn, None, Some(100_000));
        assert_eq!((all.sentences.len(), all.total), (500, 550));

        let wire = serde_json::to_value(&all).unwrap();
        assert!(wire["sentences"][0]["inDeck"].is_boolean() && wire["total"] == 550, "{wire}");
    });
}

#[test]
fn word_hit_marks_cards_in_progress() {
    with_app(|app| {
        let casa = || word_search(app.state(), "casa".into(), 1).remove(0);
        let word = casa();
        assert!(!word.in_deck && !word.known);

        {
            let state = app.state();
            let conn = state.user.lock().unwrap();
            deck::introduce(&conn, word.word_id).unwrap();
        }
        let learning = casa();
        assert!(learning.in_deck, "a word with a card is in the deck");
        assert!(!learning.known, "a word just met is not known yet");
        assert_eq!(serde_json::to_value(&learning).unwrap()["inDeck"], true);
        assert!(word_detail(app.state(), word.word_id).unwrap().word.in_deck);

        word_mark_known(app.state(), word.word_id).unwrap();
        let known = casa();
        assert!(known.in_deck && known.known);

        word_reset(app.state(), word.word_id).unwrap();
        assert!(!casa().in_deck);
    });
}

// --- Explorar: search -----------------------------------------------------------

/// The bundled dictionary, for what no command shows.
fn dictionary() -> ContentDb {
    ContentDb::open(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap()
}

/// The lemmas a search finds, best first.
fn found(app: &TestApp, query: &str, limit: i64) -> Vec<String> {
    word_search(app.state(), query.into(), limit).into_iter().map(|w| w.lemma).collect()
}

#[test]
fn search_finds_words_typed_without_accents() {
    with_app(|app| {
        for (typed, word) in [("tambien", "también"), ("arbol", "árbol"), ("nino", "niño"), ("espanol", "español"), (" ARBOL ", "árbol")] {
            assert_eq!(found(app, typed, 5).first().map(String::as_str), Some(word), "{typed}");
        }
    });
}

#[test]
fn search_finds_the_lemma_of_an_inflected_form() {
    with_app(|app| {
        assert_eq!(found(app, "tengo", 5)[0], "tener");
        assert_eq!(found(app, "vas", 5)[0], "ir");
        // a form of two verbs: both, the commoner first
        assert_eq!(found(app, "fue", 2), ["ser", "ir"]);
        // and both before a commoner word that only starts so
        assert_eq!(found(app, "pare", 3), ["parar", "parir", "parecer"]);
        // and a form typed without its accent
        assert_eq!(found(app, "comio", 3)[0], "comer");
        assert_eq!(found(app, "ninos", 3), ["niño"]);
    });
}

#[test]
fn search_puts_the_exact_lemma_first() {
    with_app(|app| {
        // short words, which are inside a great many others and their meanings
        for lemma in ["ave", "fe", "mar", "o", "e", "u", "ex", "sol", "red"] {
            assert_eq!(found(app, lemma, 5)[0], lemma);
        }
        // and any word at all: every 25th of the commonest
        let sample: Vec<(i64, String)> = {
            let content = dictionary();
            let mut stmt = content.conn.prepare("SELECT rank, lemma FROM words WHERE rank <= 3000 AND rank % 25 = 0 ORDER BY rank").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert!(sample.len() >= 100, "{} words", sample.len());
        for (rank, lemma) in &sample {
            // (by rank: the list has words nobody wants printed)
            assert_eq!(found(app, lemma, 5).first(), Some(lemma), "the word of rank {rank} is not first when searched for");
        }
    });
}

#[test]
fn search_prefers_the_spelling_as_typed() {
    with_app(|app| {
        assert_eq!(found(app, "ano", 2), ["ano", "año"]);
        assert_eq!(found(app, "año", 2), ["año", "ano"]);
        // a verb form typed with its accent: the verb, and the noun that is
        // spelled so without it
        let mut canto = found(app, "cantó", 2);
        canto.sort();
        assert_eq!(canto, ["cantar", "canto"]);
        // Among the words it is a form of, those that have it as typed come
        // first, however common the others: "esta" is a form of "este", and
        // "está" one of "estar".
        assert_eq!(found(app, "esta", 3), ["esta", "este", "estar"]);
        assert_eq!(found(app, "está", 3), ["esta", "estar", "este"]);
    });
}

#[test]
fn search_with_enye_finds_only_words_that_have_it() {
    with_app(|app| {
        // "ñ" alone: the words with it, not every word that starts with "n"
        let enye = found(app, "ñ", 30);
        assert!(!enye.is_empty());
        assert!(enye.iter().all(|lemma| lemma.contains('ñ')), "{enye:?}");
        // the commonest of them first, though none starts with "ñ": "niño"
        // starts with "n", but that puts it before no commoner word
        assert_eq!(enye[..3], ["año", "señor", "pequeño"], "{enye:?}");
        for typed in ["Ñ", " ñ "] {
            assert_eq!(found(app, typed, 30), enye, "{typed:?}");
        }
        // "niñ" is the start of "niño", not of "ninguno" or "ni"
        let nin = found(app, "niñ", 10);
        assert_eq!(nin.first().map(String::as_str), Some("niño"));
        assert!(nin.iter().all(|lemma| lemma.contains('ñ')), "{nin:?}");
        // accents are still folded around it
        assert_eq!(found(app, "pequeñisimo", 3), found(app, "pequeñísimo", 3));
    });
}

#[test]
fn search_matches_english_glosses_as_whole_words() {
    with_app(|app| {
        assert_eq!(found(app, "have", 2), ["haber", "tener"]);
        assert_eq!(found(app, "to have", 2), ["haber", "tener"]);
        // "eat" is in "great" and "weather" as well, the glosses of commoner words
        assert_eq!(found(app, "eat", 1), ["comer"]);
        // and "ave" is in "to have": found for it, but as a piece of a word
        // only, after the word itself and those that start with it
        let ave = found(app, "ave", 50);
        let at = |lemma: &str| ave.iter().position(|l| l == lemma).unwrap_or_else(|| panic!("{lemma} is not found for \"ave\": {ave:?}"));
        assert_eq!(at("ave"), 0);
        assert!(at("averiguar") < at("haber"), "{ave:?}");
    });
}

#[test]
fn search_does_not_mind_how_it_is_typed() {
    with_app(|app| {
        // punctuation, spaces, an article, and accents that are characters of
        // their own, as a Mac pastes them
        for (typed, same_as) in [
            ("¿casa?", "casa"),
            ("casa,", "casa"),
            ("  to   have ", "to have"),
            ("Man\u{303}ana", "mañana"),
            ("a\u{301}rbol.", "árbol"),
            ("don’t", "don't"),
        ] {
            let plain = found(app, same_as, 10);
            assert!(!plain.is_empty(), "{same_as}");
            assert_eq!(found(app, typed, 10), plain, "{typed}");
        }
        for (typed, first) in
            [("la casa", "casa"), ("El agua", "agua"), ("los niños", "niño"), ("una mesa.", "mesa"), ("the house", "casa"), ("a lot", "mucho")]
        {
            assert_eq!(found(app, typed, 5).first().map(String::as_str), Some(first), "{typed}");
        }
        // an article on its own is the word that was asked for
        assert_eq!(found(app, "la", 1), ["la"]);
        assert_eq!(found(app, "la casa", 3).len(), 3);
        // and phrases are found as words are
        let phrase = |typed: &str| phrase_search(app.state(), typed.into(), 3).into_iter().map(|p| p.es).collect::<Vec<_>>();
        assert_eq!(phrase("¡Por  favor!"), phrase("por favor"));
        assert!(!phrase("por favor").is_empty());
    });
}

#[test]
fn empty_search_lists_the_commonest_words() {
    with_app(|app| {
        for nothing in ["", "   "] {
            let ranks: Vec<i64> = word_search(app.state(), nothing.into(), 50).iter().map(|w| w.rank).collect();
            assert_eq!(ranks, (1..=50).collect::<Vec<i64>>(), "{nothing:?}");
        }
        // only nothing does that: SQL's wildcards are characters like any other
        assert!(found(app, "%", 5).is_empty() && found(app, "_", 5).is_empty());
        assert!(found(app, "zzzz", 5).is_empty());
    });
}

#[test]
fn a_negative_search_limit_is_no_limit() {
    with_app(|app| {
        // as in SQL, which the limit was once handed to as it came
        let (some, all) = (found(app, "casa", 3), found(app, "casa", -1));
        assert_eq!(some.len(), 3);
        assert!(all.len() > 3 && all[..3] == some[..], "{} found", all.len());
        assert!(found(app, "", -1).len() > 50);
    });
}

#[test]
fn content_search_keys_are_current() {
    // The dictionary stores every lemma and form as `search_key` folds it. A
    // change to the folding without a rebuild (or the other way round) would
    // leave words that can no longer be found.
    let content = dictionary();
    let mut stmt = content.conn.prepare("SELECT lemma, lemma_key FROM words").unwrap();
    let words: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    assert!(words.len() > 10_000);
    let stale = words.iter().filter(|(lemma, key)| tilde_core::search_key(lemma) != *key).count();
    assert_eq!(stale, 0, "lemmas whose stored key is not their search key");

    // a form that reads the same folded needs no key; every other has one,
    // and there are no keys but those
    let mut stmt = content.conn.prepare("SELECT form, word_id FROM forms").unwrap();
    let forms: Vec<(String, i64)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    let needed: HashSet<(String, i64)> = forms
        .into_iter()
        .filter_map(|(form, word_id)| {
            let key = tilde_core::search_key(&form);
            (key != form).then_some((key, word_id))
        })
        .collect();
    let mut stmt = content.conn.prepare("SELECT key, word_id FROM form_keys").unwrap();
    let stored: HashSet<(String, i64)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    assert!(needed.len() > 10_000);
    assert_eq!((needed.difference(&stored).count(), stored.difference(&needed).count()), (0, 0), "(forms without their key, keys of no form)");
}

// --- example sentences -----------------------------------------------------------

#[test]
fn examples_are_about_the_word_on_the_card() {
    let content = dictionary();
    let id = |lemma: &str| content.word_ids_by_lemma(lemma)[0];
    // Words that were shown sentences about another word: "padres" was
    // listed with "madre", "ellos" with "ella" and "los" with "la", as if a
    // counterpart were a form.
    for lemma in ["madre", "ella", "la", "tía", "comer"] {
        let own: HashSet<String> = content.forms_of(id(lemma)).into_iter().map(|(form, _)| form).collect();
        let examples = content.sentences_for_word(id(lemma), 12);
        assert_eq!(examples.len(), 12, "{lemma}");
        for s in &examples {
            assert!(own.contains(&s.form), "{lemma}: \"{}\" is shown for its \"{}\"", s.es, s.form);
            assert!(s.es.to_lowercase().contains(&s.form), "{lemma}: no \"{}\" in \"{}\"", s.form, s.es);
        }
    }
    // and a word spelled like a form of a commoner one: the wine, not "he came"
    let vino = content.sentences_for_word(id("vino"), 1).remove(0);
    assert!(vino.en.as_deref().unwrap_or("").to_lowercase().contains("wine"), "{} / {:?}", vino.es, vino.en);
}

#[test]
fn no_link_rides_on_another_words_headword_without_a_reason() {
    // A token that is a word's own name is that word's, unless the English
    // sentence shows the meaning of another word it is a form of, or what
    // stands before it rules the first out ("se acerca" is no "about").
    let content = dictionary();
    let mut stmt = content
        .conn
        .prepare(
            "SELECT s.es, l.form, w.lemma FROM sentence_links l
             JOIN words w ON w.id = l.word_id JOIN sentences s ON s.id = l.sentence_id
             WHERE l.quality = 1 AND l.form != w.lemma
               -- (one that mostly is a form of another is no such name: era)
               AND EXISTS (SELECT 1 FROM words o WHERE o.lemma = l.form AND o.id != w.id AND NOT o.homograph)
               -- the English shows several of its readings, so none for certain
               AND (SELECT COUNT(*) FROM sentence_links k WHERE k.sentence_id = l.sentence_id AND k.form = l.form) = 1",
        )
        .unwrap();
    let riding: Vec<(String, String, String)> =
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap().map(|r| r.unwrap()).collect();
    let before = [
        "me", "te", "se", "nos", "os", "le", "les", "he", "has", "ha", "hemos", "han",
    ];
    let unexplained: Vec<_> = riding
        .iter()
        // part of a name: "la Edad Media"
        .filter(|(es, form, _)| !es.split(|c: char| !c.is_alphabetic()).any(|w| w != form && w.to_lowercase() == *form))
        .filter(|(es, form, _)| {
            let es = es.to_lowercase();
            let words: Vec<&str> = es.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).collect();
            // "hubiera hecho", "haberlo dejado", "habrán pasado"
            let haber = |w: &str| ["hab", "hub", "hay"].iter().any(|start| w.starts_with(start));
            !words.windows(2).any(|w| w[1] == form && (before.contains(&w[0]) || haber(w[0])))
        })
        .collect();
    // (in "pasó la semana pasada" the English shows both of pasada's readings,
    // but one of them has its link from "pasó")
    assert!(unexplained.len() <= 5, "{} of {}: {:?}", unexplained.len(), riding.len(), &unexplained[..unexplained.len().min(20)]);
    // (the links there are to count)
    let (links, confirmed): (i64, i64) =
        content.conn.query_row("SELECT COUNT(*), SUM(quality = 0) FROM sentence_links", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    assert!(links > 100_000 && confirmed > 0 && confirmed < links, "{confirmed} of {links} links are confirmed");
}

#[test]
fn e_is_linked_only_where_e_is_written() {
    // "e" is "and" before an i-sound; the letter's plural "es" once gave it
    // every sentence with "es" in it
    let content = dictionary();
    let e = content.word_ids_by_lemma("e")[0];
    let mut stmt = content.conn.prepare("SELECT form, COUNT(*) FROM sentence_links WHERE word_id = ?1 GROUP BY form").unwrap();
    let forms: Vec<(String, i64)> = stmt.query_map([e], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    assert!(matches!(forms.as_slice(), [(form, links)] if form == "e" && *links > 0), "{forms:?}");
}

#[test]
fn the_ungrammatical_el_example_is_gone() {
    let content = dictionary();
    let there: i64 = content
        .conn
        .query_row("SELECT COUNT(*) FROM sentences WHERE LOWER(TRIM(es)) = 'depende el contexto.'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(there, 0);
}

#[test]
fn every_top_2000_word_has_an_example() {
    let content = dictionary();
    let mut stmt = content.conn.prepare("SELECT id, rank FROM words WHERE rank <= 2000 ORDER BY rank").unwrap();
    let words: Vec<(i64, i64)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(|r| r.unwrap()).collect();
    assert_eq!(words.len(), 2000);
    // (by rank: the list has words nobody wants printed)
    let without: Vec<i64> =
        words.iter().filter(|(id, _)| content.sentences_for_word(*id, 1).is_empty()).map(|(_, rank)| *rank).collect();
    assert!(without.is_empty(), "the words of these ranks have no example: {without:?}");
}

// --- Spanish definitions ----------------------------------------------------------

#[test]
fn common_words_have_their_everyday_spanish_definition() {
    let content = dictionary();
    let definition = |lemma: &str| {
        let id = content.word_ids_by_lemma(lemma).first().copied();
        id.and_then(|id| content.word(id)).unwrap_or_else(|| panic!("\"{lemma}\" is not a word any more")).gloss_es
    };
    // each once had the first sense Wikcionario lists, whatever it was: the
    // horse-drawn carriage for "coche"
    for (lemma, says) in [("coche", "ruedas"), ("avión", "vuela"), ("broma", "reír"), ("casa", "vive")] {
        let text = definition(lemma).unwrap_or_else(|| panic!("{lemma} has no Spanish definition"));
        assert!(text.contains(says), "{lemma}: {text}");
    }
    assert!(definition("vosotros").is_some());
    // none carries Wikcionario's markup: table cells, lists of related
    // words, footnote marks
    let marked: i64 = content
        .conn
        .query_row(
            "SELECT COUNT(*) FROM words WHERE instr(gloss_es, '¦') > 0 OR instr(gloss_es, ':*') > 0 OR instr(gloss_es, '^(') > 0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(marked, 0);
    let defined: i64 = content.conn.query_row("SELECT COUNT(*) FROM words WHERE gloss_es IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert!(defined > 9_000, "{defined} words have a Spanish definition");
}

/// Field names of an `export interface` in `src/lib/contract.ts`.
fn ts_interface_keys(name: &str) -> Vec<String> {
    let ts = include_str!("../../../src/lib/contract.ts");
    let start = ts
        .find(&format!("export interface {name} {{"))
        .unwrap_or_else(|| panic!("no interface {name} in contract.ts"));
    let body = &ts[start..start + ts[start..].find("\n}").unwrap()];
    let mut keys: Vec<String> = body
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.starts_with("/*") && !l.starts_with('*') && !l.starts_with("//"))
        .filter_map(|l| l.split_once(':'))
        .map(|(k, _)| k.trim_end_matches('?').to_string())
        .collect();
    keys.sort();
    keys
}

#[test]
fn stats_word_and_sentence_wire_formats_match_contract_ts() {
    // Each sample is what a command returns, not a struct written out here:
    // a field added to one of these types changes contract.ts, not this test.
    with_app(|app| {
        // as after an automatic backup that failed, so that `lastError` is filled in
        let in_the_way = backup::default_folder(&app.state().app_dir);
        std::fs::write(&in_the_way, b"a file").unwrap();
        play_one_round(app);
        sql(app, "DELETE FROM cards");
        std::fs::remove_file(&in_the_way).unwrap();
        let folder = serde_json::to_value(backup_folder(app.state())).unwrap();
        backup_export(app.state()).unwrap();
        let backup = serde_json::to_value(&backup_folder(app.state()).backups[0]).unwrap();
        // a word with synonyms and set phrases
        let pasar = word_search(app.state(), "pasar".into(), 1).remove(0).word_id;
        let detail = serde_json::to_value(word_detail(app.state(), pasar).unwrap()).unwrap();
        let start = session_start(app.state(), SessionKind::Quick);
        let i = first_quiz(&start);
        answer(app, &start, i, false);
        round_undo(app.state(), start.session_id, match_round_id(&start.rounds[i]), Some(UndoReason::AlsoRight)).unwrap();
        let disputed = serde_json::to_value(&disputed_list(app.state())[0]).unwrap();
        let tenses = serde_json::to_value(tenses_list(app.state())).unwrap();
        let id = stories_list(app.state()).remove(0).id;
        let story = serde_json::to_value(story_get(app.state(), id.clone()).unwrap()).unwrap();
        let check = tense_check_start(app.state(), "futuro".into()).unwrap();
        let summary = serde_json::to_value(session_finish(app.state(), check.session_id)).unwrap();
        let lesson = serde_json::to_value(lesson_get(app.state(), "ser-estar".into()).unwrap()).unwrap();
        let practice = lesson_start(app.state(), "ser-estar".into()).unwrap();
        (0..practice.rounds.len()).for_each(|i| drop(answer(app, &practice, i, true)));
        let practised = serde_json::to_value(session_finish(app.state(), practice.session_id)).unwrap();
        let added = serde_json::to_value(own_add_word(app.state(), pasar, None).unwrap()).unwrap();
        insert_cards(app, &teachable(app)[..60].iter().map(|w| w.word_id).collect::<Vec<_>>(), 2, 0);
        sql(app, "INSERT INTO events(ts, kind, xp) VALUES (0, 'session', 500); DELETE FROM reviews;
             UPDATE cards SET reps = 2; INSERT INTO reviews(word_id, ts, grade) SELECT word_id, 0, 3 FROM cards;
             INSERT INTO reviews(word_id, ts, grade) SELECT word_id, 864000, 3 FROM cards;");
        let progress = serde_json::to_value(progress_get(app.state())).unwrap();
        let level = session::level_info(500);
        let samples = [
            ("OwnWord", added["word"].clone()),
            ("OwnAdded", added),
            ("Topics", serde_json::to_value(topics_list(app.state())).unwrap()),
            ("TopicInfo", serde_json::to_value(topics_list(app.state())).unwrap()["topics"][0].clone()),
            ("TopicDetail", serde_json::to_value(topic_get(app.state(), "casa".into()).unwrap()).unwrap()),
            ("OwnLookup", serde_json::to_value(own_lookup(app.state(), "pasar".into())).unwrap()),
            ("Lasted", progress["lasted"][0].clone()),
            ("ReadNow", progress["sentences"][0].clone()),
            ("Situation", progress["situations"][0].clone()),
            ("SituationWord", progress["situations"][0]["words"][0].clone()),
            ("Progress", progress),
            ("StuckWord", serde_json::to_value(&progress_words(app.state())[0]).unwrap()),
            ("Gift", serde_json::to_value(&gifts_list(app.state())[0]).unwrap()),
            ("LevelInfo", serde_json::to_value(level).unwrap()),
            ("LessonInfo", serde_json::to_value(&lessons_list(app.state())[0]).unwrap()),
            ("Bilingual", lesson["title"].clone()),
            ("LessonPart", lesson["parts"][0].clone()),
            ("LessonText", lesson),
            ("LessonDone", practised["lesson"].clone()),
            ("GrammarNote", serde_json::to_value(&practice.rounds[0]).unwrap()["grammar"].clone()),
            ("SessionStart", serde_json::to_value(&start).unwrap()),
            ("TenseCheck", summary["tenseCheck"].clone()),
            ("SessionSummary", summary),
            ("TenseInfo", tenses["tenses"][0].clone()),
            ("StoryInfo", story["info"].clone()),
            ("StorySentence", story["paragraphs"][0][0].clone()),
            ("StoryPiece", story["paragraphs"][0][0]["pieces"][0].clone()),
            ("StoryQuestion", story["questions"][0].clone()),
            ("Bilingual", story["info"]["title"].clone()),
            ("Story", story),
            ("StoryDone", serde_json::to_value(story_finish(app.state(), id, 0, 0).unwrap()).unwrap()),
            ("LifeDone", serde_json::to_value(mission_done(app.state(), "que-rico".into(), "well".into()).unwrap()).unwrap()),
            ("Piece", serde_json::to_value(&pieces_list(app.state())[0]).unwrap()),
            ("PieceLine", serde_json::to_value(&pieces_list(app.state())[0].lines[0]).unwrap()),
            ("MissionInfo", serde_json::to_value(&missions_get(app.state()).missions[0]).unwrap()),
            ("Said", serde_json::to_value(&missions_get(app.state()).said[0]).unwrap()),
            ("Missions", serde_json::to_value(missions_get(app.state())).unwrap()),
            ("Settings", serde_json::to_value(settings_get(app.state())).unwrap()),
            ("TenseList", tenses),
            ("WordHit", serde_json::to_value(word_search(app.state(), "casa".into(), 1).remove(0)).unwrap()),
            ("WordDetail", detail.clone()),
            ("SynonymGroup", detail["synonyms"][0].clone()),
            ("WordLink", detail["synonyms"][0]["words"][0].clone()),
            ("Phrase", detail["phrases"][0].clone()),
            ("ExSentence", detail["sentences"][0].clone()),
            ("SentencePage", serde_json::to_value(sentences_list(app.state(), None, None)).unwrap()),
            ("StatsData", serde_json::to_value(stats_get(app.state())).unwrap()),
            ("Disputed", disputed),
            ("RoundFeedback", serde_json::to_value(answer(app, &start, i, false)).unwrap()),
            ("Notice", serde_json::to_value(Notice { what: "damaged".into(), at: 0, aside: None, recovered: None, others: false }).unwrap()),
            ("BackupProblem", folder["lastError"].clone()),
            ("BackupInfo", backup),
            ("BackupFolder", folder),
        ];
        for (name, value) in samples {
            let fields = value.as_object().unwrap_or_else(|| panic!("{name} is not an object: {value}"));
            let mut keys: Vec<String> = fields.keys().cloned().collect();
            keys.sort();
            assert_eq!(keys, ts_interface_keys(name), "{name} in types.rs and in contract.ts");
        }
    });
}
