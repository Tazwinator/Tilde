//! The desktop shell: a Tauri window over `tilde_app`. Each command here is a
//! one-line wrapper that hands Tauri's managed state to the plain function
//! of the same name, so the web server (crates/tilde-server) can call exactly
//! the same code.

use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::{Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
use tilde_app::content::ContentDb;
use tilde_app::{backup, lock_instance, open_progress, set_aside_message, tts, AppState};
use tilde_core::types::{
    BackupFolder, Badge, Disputed, Gift, ImportReport, LessonInfo, LessonText, LifeDone, Missions, OwnAdded, OwnLookup, OwnWord, Phrase,
    Piece, PieceLine, PlacementAnswer, PlacementQuiz, PlacementResult, Profile, Progress, RoundFeedback, RoundResult, SaidWord, SentencePage,
    SessionKind, SessionStart, SessionSummary, Settings, StatsData, Story, StoryDone, StoryInfo, StuckWord, TenseList, TopicDetail, TopicShare,
    Topics, TtsInfo, UndoReason, WordDetail, WordHit,
};

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command(async)]
fn profile_get(state: State<AppState>) -> Profile {
    tilde_app::profile_get(&state)
}

#[tauri::command(async)]
fn session_start(state: State<AppState>, kind: SessionKind, can_record: Option<bool>) -> SessionStart {
    tilde_app::session_start(&state, kind, can_record)
}

#[tauri::command(async)]
fn round_submit(state: State<AppState>, session_id: i64, round_id: i64, result: RoundResult) -> Result<RoundFeedback, String> {
    tilde_app::round_submit(&state, session_id, round_id, result)
}

#[tauri::command(async)]
fn round_undo(
    state: State<AppState>,
    session_id: i64,
    round_id: i64,
    reason: Option<UndoReason>,
) -> Result<RoundFeedback, String> {
    tilde_app::round_undo(&state, session_id, round_id, reason)
}

#[tauri::command(async)]
fn session_finish(state: State<AppState>, session_id: i64) -> SessionSummary {
    tilde_app::session_finish(&state, session_id)
}

#[tauri::command(async)]
fn progress_get(state: State<AppState>) -> Progress {
    tilde_app::progress_get(&state)
}

#[tauri::command(async)]
fn progress_words(state: State<AppState>) -> Vec<StuckWord> {
    tilde_app::progress_words(&state)
}

#[tauri::command(async)]
fn gifts_list(state: State<AppState>) -> Vec<Gift> {
    tilde_app::gifts_list(&state)
}

#[tauri::command(async)]
fn disputed_list(state: State<AppState>) -> Vec<Disputed> {
    tilde_app::disputed_list(&state)
}

#[tauri::command(async)]
fn disputed_remove(state: State<AppState>, id: i64) -> Result<(), String> {
    tilde_app::disputed_remove(&state, id)
}

#[tauri::command(async)]
fn tenses_list(state: State<AppState>) -> TenseList {
    tilde_app::tenses_list(&state)
}

#[tauri::command(async)]
fn tense_open(state: State<AppState>, key: String, open: bool) -> Result<TenseList, String> {
    tilde_app::tense_open(&state, key, open)
}

#[tauri::command(async)]
fn tense_check_start(state: State<AppState>, key: String) -> Result<SessionStart, String> {
    tilde_app::tense_check_start(&state, key)
}

#[tauri::command(async)]
fn lessons_list(state: State<AppState>) -> Vec<LessonInfo> {
    tilde_app::lessons_list(&state)
}

#[tauri::command(async)]
fn lesson_get(state: State<AppState>, id: String) -> Result<LessonText, String> {
    tilde_app::lesson_get(&state, id)
}

#[tauri::command(async)]
fn lesson_start(state: State<AppState>, id: String) -> Result<SessionStart, String> {
    tilde_app::lesson_start(&state, id)
}

#[tauri::command(async)]
fn stories_list(state: State<AppState>) -> Vec<StoryInfo> {
    tilde_app::stories_list(&state)
}

#[tauri::command(async)]
fn story_get(state: State<AppState>, id: String) -> Result<Story, String> {
    tilde_app::story_get(&state, id)
}

#[tauri::command(async)]
fn story_finish(state: State<AppState>, id: String, correct: usize, duration_ms: i64) -> Result<StoryDone, String> {
    tilde_app::story_finish(&state, id, correct, duration_ms)
}

#[tauri::command(async)]
fn missions_get(state: State<AppState>) -> Missions {
    tilde_app::missions_get(&state)
}

#[tauri::command(async)]
fn mission_pick(state: State<AppState>, id: Option<String>) -> Result<Missions, String> {
    tilde_app::mission_pick(&state, id)
}

#[tauri::command(async)]
fn missions_rest(state: State<AppState>) -> Result<Missions, String> {
    tilde_app::missions_rest(&state)
}

#[tauri::command(async)]
fn missions_places(state: State<AppState>, off: Vec<String>) -> Result<Missions, String> {
    tilde_app::missions_places(&state, off)
}

#[tauri::command(async)]
fn mission_done(state: State<AppState>, id: String, how: String) -> Result<LifeDone, String> {
    tilde_app::mission_done(&state, id, how)
}

#[tauri::command(async)]
fn said_note(state: State<AppState>, id: i64, note: String) -> Result<(), String> {
    tilde_app::said_note(&state, id, note)
}

#[tauri::command(async)]
fn said_remove(state: State<AppState>, id: i64) -> Result<(), String> {
    tilde_app::said_remove(&state, id)
}

#[tauri::command(async)]
fn pieces_list(state: State<AppState>) -> Vec<Piece> {
    tilde_app::pieces_list(&state)
}

#[tauri::command(async)]
fn piece_save(state: State<AppState>, id: Option<String>, title: String, lines: Vec<PieceLine>) -> Result<Piece, String> {
    tilde_app::piece_save(&state, id, title, lines)
}

#[tauri::command(async)]
fn piece_delete(state: State<AppState>, id: String) -> Result<(), String> {
    tilde_app::piece_delete(&state, id)
}

#[tauri::command(async)]
fn piece_rehearsed(state: State<AppState>, id: String, help: i64, duration_ms: i64) -> Result<LifeDone, String> {
    tilde_app::piece_rehearsed(&state, id, help, duration_ms)
}

#[tauri::command(async)]
fn piece_performed(state: State<AppState>, id: String) -> Result<LifeDone, String> {
    tilde_app::piece_performed(&state, id)
}

#[tauri::command(async)]
fn placement_status(state: State<AppState>) -> Option<PlacementResult> {
    tilde_app::placement_status(&state)
}

#[tauri::command(async)]
fn placement_start(state: State<AppState>) -> PlacementQuiz {
    tilde_app::placement_start(&state)
}

#[tauri::command(async)]
fn placement_submit(state: State<AppState>, answers: Vec<PlacementAnswer>, again: bool) -> Result<PlacementResult, String> {
    tilde_app::placement_submit(&state, answers, again)
}

#[tauri::command(async)]
fn word_search(state: State<AppState>, query: String, limit: i64) -> Vec<WordHit> {
    tilde_app::word_search(&state, query, limit)
}

#[tauri::command(async)]
fn phrase_search(state: State<AppState>, query: String, limit: i64) -> Vec<Phrase> {
    tilde_app::phrase_search(&state, query, limit)
}

#[tauri::command(async)]
fn word_detail(state: State<AppState>, word_id: i64) -> Option<WordDetail> {
    tilde_app::word_detail(&state, word_id)
}

#[tauri::command(async)]
fn word_mark_known(state: State<AppState>, word_id: i64) -> Result<(), String> {
    tilde_app::word_mark_known(&state, word_id)
}

#[tauri::command(async)]
fn word_reset(state: State<AppState>, word_id: i64) -> Result<(), String> {
    tilde_app::word_reset(&state, word_id)
}

#[tauri::command(async)]
fn own_list(state: State<AppState>) -> Vec<OwnWord> {
    tilde_app::own_list(&state)
}

#[tauri::command(async)]
fn own_lookup(state: State<AppState>, text: String) -> OwnLookup {
    tilde_app::own_lookup(&state, text)
}

#[tauri::command(async)]
fn own_add_word(state: State<AppState>, word_id: i64, heard: Option<String>) -> Result<OwnAdded, String> {
    tilde_app::own_add_word(&state, word_id, heard)
}

#[tauri::command(async)]
fn own_add_text(state: State<AppState>, es: String, en: Option<String>) -> Result<OwnAdded, String> {
    tilde_app::own_add_text(&state, es, en)
}

#[tauri::command(async)]
fn own_edit_text(state: State<AppState>, id: i64, es: String, en: Option<String>) -> Result<OwnWord, String> {
    tilde_app::own_edit_text(&state, id, es, en)
}

#[tauri::command(async)]
fn own_remove(state: State<AppState>, id: i64) -> Result<(), String> {
    tilde_app::own_remove(&state, id)
}

#[tauri::command(async)]
fn topics_list(state: State<AppState>) -> Topics {
    tilde_app::topics_list(&state)
}

#[tauri::command(async)]
fn topics_choose(state: State<AppState>, on: Vec<String>, share: TopicShare) -> Result<Topics, String> {
    tilde_app::topics_choose(&state, on, share)
}

#[tauri::command(async)]
fn topic_get(state: State<AppState>, key: String) -> Result<TopicDetail, String> {
    tilde_app::topic_get(&state, key)
}

#[tauri::command(async)]
fn topic_set_word(state: State<AppState>, key: String, word_id: i64, belongs: bool) -> Result<TopicDetail, String> {
    tilde_app::topic_set_word(&state, key, word_id, belongs)
}

#[tauri::command(async)]
fn topic_create(state: State<AppState>, name: String, icon: String) -> Result<TopicDetail, String> {
    tilde_app::topic_create(&state, name, icon)
}

#[tauri::command(async)]
fn topic_rename(state: State<AppState>, key: String, name: String, icon: String) -> Result<TopicDetail, String> {
    tilde_app::topic_rename(&state, key, name, icon)
}

#[tauri::command(async)]
fn topic_delete(state: State<AppState>, key: String) -> Result<(), String> {
    tilde_app::topic_delete(&state, key)
}

#[tauri::command(async)]
fn tts_speak(state: State<AppState>, text: String) -> Option<String> {
    tilde_app::tts_speak(&state, text)
}

#[tauri::command(async)]
fn tts_info(state: State<AppState>) -> TtsInfo {
    tilde_app::tts_info(&state)
}

#[tauri::command(async)]
fn hearing_wake(state: State<AppState>) -> bool {
    tilde_app::hearing_wake(&state)
}

#[tauri::command(async)]
fn hearing_listen(state: State<AppState>, text: String, recording: String) -> Option<Vec<SaidWord>> {
    tilde_app::hearing_listen(&state, text, recording)
}

#[tauri::command(async)]
fn content_credits(state: State<AppState>) -> String {
    tilde_app::content_credits(&state)
}

#[tauri::command(async)]
fn srt_import(state: State<AppState>, title: String, text: String) -> Result<ImportReport, String> {
    tilde_app::srt_import(&state, title, text)
}

#[tauri::command(async)]
fn sentences_list(state: State<AppState>, before_id: Option<i64>, limit: Option<i64>) -> SentencePage {
    tilde_app::sentences_list(&state, before_id, limit)
}

#[tauri::command(async)]
fn sentence_add_to_deck(state: State<AppState>, id: i64) -> Result<(), String> {
    tilde_app::sentence_add_to_deck(&state, id)
}

#[tauri::command(async)]
fn stats_get(state: State<AppState>) -> StatsData {
    tilde_app::stats_get(&state)
}

#[tauri::command(async)]
fn settings_get(state: State<AppState>) -> Settings {
    tilde_app::settings_get(&state)
}

#[tauri::command(async)]
fn settings_set(state: State<AppState>, settings: Settings) -> Result<Settings, String> {
    tilde_app::settings_set(&state, settings)
}

#[tauri::command(async)]
fn badges_list(state: State<AppState>) -> Vec<Badge> {
    tilde_app::badges_list(&state)
}

#[tauri::command(async)]
fn backup_folder(state: State<AppState>) -> BackupFolder {
    tilde_app::backup_folder(&state)
}

#[tauri::command(async)]
fn backup_folder_set(state: State<AppState>, dir: Option<String>) -> Result<BackupFolder, String> {
    tilde_app::backup_folder_set(&state, dir)
}

#[tauri::command(async)]
fn backup_export(state: State<AppState>) -> Result<String, String> {
    tilde_app::backup_export(&state)
}

#[tauri::command(async)]
fn backup_import(state: State<AppState>, bytes: Vec<u8>) -> Result<(), String> {
    tilde_app::backup_import(&state, bytes)
}

#[tauri::command(async)]
fn backup_restore(state: State<AppState>, path: String) -> Result<(), String> {
    tilde_app::backup_restore(&state, path)
}

#[tauri::command(async)]
fn progress_reset(state: State<AppState>) -> Result<(), String> {
    tilde_app::progress_reset(&state)
}

// ---------------------------------------------------------------------------
// Bootstrap
// ---------------------------------------------------------------------------

fn resolve_content_db(app: &tauri::AppHandle) -> PathBuf {
    if let Ok(resource_dir) = app.path().resource_dir() {
        let p = resource_dir.join("resources/content.db");
        if p.exists() {
            return p;
        }
    }
    // dev fallback: cwd is src-tauri during `tauri dev`
    let p = PathBuf::from("resources/content.db");
    if p.exists() {
        return p;
    }
    let p = PathBuf::from("../resources/content.db");
    if p.exists() {
        return p;
    }
    // the bundled location, so the error names where it should have been
    app.path()
        .resource_dir()
        .map(|d| d.join("resources/content.db"))
        .unwrap_or_else(|_| PathBuf::from("resources/content.db"))
}

/// Held for as long as this process runs; the OS lets go of it when the
/// process ends, however it ends.
static INSTANCE_LOCK: OnceLock<std::fs::File> = OnceLock::new();

/// Tilde can't run without its data. With no AppState the webview has
/// nothing to show, so say why in a native dialog and quit when it closes.
fn cannot_start(app: &tauri::App, message: String) {
    eprintln!("{message}");
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    let handle = app.handle().clone();
    app.dialog()
        .message(message)
        .title("Tilde no puede arrancar")
        .kind(MessageDialogKind::Error)
        .show(move |_| handle.exit(1));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    // Registered first: a second launch stops here, before it opens anything,
    // and brings the first one's window forward instead.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        // No state means the "can't start" dialog is up, with the window
        // hidden behind it on purpose.
        if app.try_state::<AppState>().is_none() {
            return;
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let _ = std::fs::create_dir_all(&app_dir);
            match lock_instance(&app_dir) {
                Ok(Some(lock)) => {
                    let _ = INSTANCE_LOCK.set(lock);
                }
                Ok(None) => {}
                Err(()) => {
                    cannot_start(app, "Tilde ya está abierto. Cierra la otra ventana de Tilde y vuelve a intentarlo.".into());
                    return Ok(());
                }
            }
            let content = match ContentDb::open(&resolve_content_db(app.handle())) {
                Ok(content) => content,
                Err(e) => {
                    cannot_start(app, format!(
                        "Falta el diccionario de Tilde o está dañado. Reinstalar Tilde lo arregla; tu progreso no se toca.\n\n({e})"
                    ));
                    return Ok(());
                }
            };
            let opened = match open_progress(&app_dir) {
                Ok(opened) => opened,
                Err(e) => {
                    cannot_start(app, format!("No se pudo abrir tu progreso.\n\n{e}"));
                    return Ok(());
                }
            };
            if let Some(aside) = &opened.set_aside {
                app.dialog()
                    .message(set_aside_message(aside, opened.recovered.as_ref()))
                    .title("Tilde")
                    .kind(MessageDialogKind::Warning)
                    .show(|_| {});
            }
            let tts = tts::Tts::discover(&app_dir);
            let state = AppState::new(content, opened.conn, tts, app_dir.clone());
            state.warm_up();
            app.manage(state);
            // What a killed run left half-written. In the background: the
            // backup folder may be a slow network or synced one.
            std::thread::spawn(move || {
                let hour = std::time::Duration::from_secs(3600);
                if let Some(hour_ago) = std::time::SystemTime::now().checked_sub(hour) {
                    backup::sweep_stale(&app_dir, &tts::cache_dir(&app_dir), &backup::folder(&app_dir), hour_ago);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            profile_get,
            session_start,
            round_submit,
            round_undo,
            session_finish,
            progress_get,
            progress_words,
            gifts_list,
            disputed_list,
            disputed_remove,
            tenses_list,
            tense_open,
            tense_check_start,
            lessons_list,
            lesson_get,
            lesson_start,
            stories_list,
            story_get,
            story_finish,
            missions_get,
            mission_pick,
            missions_rest,
            missions_places,
            mission_done,
            said_note,
            said_remove,
            pieces_list,
            piece_save,
            piece_delete,
            piece_rehearsed,
            piece_performed,
            placement_status,
            placement_start,
            placement_submit,
            word_search,
            phrase_search,
            word_detail,
            word_mark_known,
            word_reset,
            own_list,
            own_lookup,
            own_add_word,
            own_add_text,
            own_edit_text,
            own_remove,
            topics_list,
            topics_choose,
            topic_get,
            topic_set_word,
            topic_create,
            topic_rename,
            topic_delete,
            tts_speak,
            tts_info,
            hearing_wake,
            hearing_listen,
            content_credits,
            srt_import,
            sentences_list,
            sentence_add_to_deck,
            stats_get,
            settings_get,
            settings_set,
            badges_list,
            backup_folder,
            backup_folder_set,
            backup_export,
            backup_import,
            backup_restore,
            progress_reset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
