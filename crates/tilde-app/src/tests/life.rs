//! Spanish in real life: what the missions and party pieces say, which
//! mission comes when, and that nothing in here ever presses the player.

use super::*;
use crate::life::missions::{self, HOW, LEVELS, PLACES};
use crate::life::pieces;
use crate::reading::words_in;
use crate::tenses::{TenseSet, TENSES};
use tilde_core::types::{Bilingual, MissionInfo};

/// Every text a player may be asked to say, or may hear, with whose it is and
/// how many words they have met by then.
fn spoken() -> Vec<(String, i64, Bilingual)> {
    let mut all = Vec::new();
    for m in missions::all() {
        let texts = [&m.say].into_iter().chain(&m.hear).chain(&m.then);
        all.extend(texts.map(|t| (m.id.to_string(), m.level, t.clone())));
    }
    for p in pieces::ready_made() {
        all.extend(p.lines.iter().map(|l| (p.id.clone(), 300, l.say.clone())));
    }
    all
}

/// And everything else they read.
fn read() -> Vec<(String, Bilingual)> {
    let mut all: Vec<(String, Bilingual)> = missions::all().iter().map(|m| (m.id.into(), m.when.clone())).collect();
    for p in pieces::ready_made() {
        let texts = [Some(&p.title), p.about.as_ref()].into_iter().chain(p.lines.iter().map(|l| l.act.as_ref())).flatten();
        all.extend(texts.map(|t| (p.id.clone(), t.clone())));
    }
    all
}

#[test]
fn every_place_has_a_mission_for_each_level() {
    let all = missions::all();
    assert!(all.is_sorted_by_key(|m| m.level), "easiest first");
    for place in PLACES {
        for level in LEVELS {
            assert!(all.iter().any(|m| m.place == place && m.level == level), "{place} has none for {level} words");
        }
    }
    for m in all {
        // to oneself there is no answer, and everybody else gives one
        assert_eq!(m.hear.is_empty(), m.place == "solo", "{}", m.id);
        assert!(m.hear.len() <= 2, "{}", m.id);
        assert!(m.say.es.chars().count() <= 60, "{}: too much to remember", m.id);
    }
    for p in pieces::ready_made() {
        assert!((3..=8).contains(&p.lines.len()), "{}: {} lines", p.id, p.lines.len());
        assert!(!p.own && pieces::own_number(&p.id).is_none());
    }
}

#[test]
fn every_text_is_whole() {
    let all = spoken().into_iter().map(|(id, _, text)| (id, text)).chain(read());
    for (id, t) in all {
        let n = |text: &str, c: char| text.matches(c).count();
        assert_eq!((n(&t.es, '¿'), n(&t.es, '¡'), n(&t.es, '«')), (n(&t.es, '?'), n(&t.es, '!'), n(&t.es, '»')), "{id}: {}", t.es);
        assert_eq!(n(&t.en, '"') % 2, 0, "{id}: {}", t.en);
        assert_eq!(t.es.contains('?'), t.en.contains('?'), "{id}: {t:?}");
        assert!(t.es.starts_with(|c: char| c.is_uppercase() || "¿¡«".contains(c)) || id == "tres-tigres", "{id}: {}", t.es);
    }
}

/// The words the dictionary doesn't have, and that are meant: names, and a
/// few forms its tables lack.
const NOT_IN_IT: &[&str] = &["ah", "alex", "dublín", "españa", "sobremesa", "trabalenguas", "trigal", "tus"];

#[test]
fn the_words_are_the_dictionarys_and_the_tenses_are_open_by_then() {
    let content = dictionary();
    let mut stmt = content.conn.prepare("SELECT tag FROM forms WHERE form = ?1").unwrap();
    let mut tags = |form: &str| -> Vec<String> { stmt.query_map([form], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect() };
    let mut wrong = Vec::new();
    for (id, text) in read() {
        for (_, word) in words_in(&text.es) {
            let form = word.to_lowercase();
            if tags(&form).is_empty() && !NOT_IN_IT.contains(&form.as_str()) {
                wrong.push(format!("{id}: \"{form}\" is no word"));
            }
        }
    }
    for (id, level, text) in spoken() {
        let open = TENSES.iter().filter(|t| t.words <= level.max(100)).fold(TenseSet::NONE, |set, t| set.with(TenseSet::of(t.key)));
        for (_, word) in words_in(&text.es) {
            let form = word.to_lowercase();
            let tags = tags(&form);
            if tags.is_empty() && !NOT_IN_IT.contains(&form.as_str()) {
                wrong.push(format!("{id}: \"{form}\" is no word"));
            }
            // some way to read it takes no tense that is still to come
            let fits = |tag: &String| open.has_all(TenseSet::of_table(tag.split('|').next().unwrap()));
            if !tags.is_empty() && !tags.iter().any(fits) && !AS_ONE_PIECE.contains(&form.as_str()) {
                wrong.push(format!("{id}: \"{form}\" is {tags:?}: {}", text.es));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Forms of a tense that comes later, in things that are said as one piece:
/// "que descanses" is "sleep well", whatever a subjunctive is.
const AS_ONE_PIECE: &[&str] = &["descanses", "perdona", "perdone", "toma"];

/// Gives the player cards for so many words.
fn meet(app: &TestApp, n: usize) {
    let ids: Vec<i64> = teachable(app).iter().take(n).map(|w| w.word_id).collect();
    insert_cards(app, &ids, 1, 0);
}

fn shown(app: &TestApp) -> MissionInfo {
    let all = missions_get(app.state());
    let now = all.now.expect("a mission");
    all.missions.into_iter().find(|m| m.id == now).unwrap()
}

/// Everything the player did, so many days earlier.
fn days_pass(app: &TestApp, days: i64) {
    user(app, |conn| {
        conn.execute("UPDATE said SET ts = ts - ?1", [days * 86400]).unwrap();
        conn.execute("UPDATE settings SET value = value - ?1 WHERE key = 'mission_no_at'", [days * 86400]).unwrap();
    });
}

#[test]
fn the_mission_shown_is_one_the_player_has_the_words_for() {
    with_app(|app| {
        assert_eq!((shown(app).level, shown(app).ready), (0, true));
        assert!(missions_get(app.state()).missions.iter().all(|m| m.ready == (m.level == 0)));
        meet(app, 120);
        assert_eq!(shown(app).level, 100);
        // those of the level first, then the easier ones, then what is still hard
        let mut levels = Vec::new();
        for _ in missions::all() {
            let mission = shown(app);
            assert!(mission.said_at.is_none());
            levels.push(mission.level);
            mission_done(app.state(), mission.id, "hard".into()).unwrap();
        }
        let mut order = levels.clone();
        order.dedup();
        assert_eq!(order, [100, 0, 300]);
        // all said: there is none to show, and any can still be said again
        assert!(missions_get(app.state()).now.is_none());
        assert!(mission_pick(app.state(), None).unwrap().now.is_none());
        mission_pick(app.state(), Some("que-rico".into())).unwrap();
        assert_eq!(shown(app).id, "que-rico");
        mission_done(app.state(), "que-rico".into(), "well".into()).unwrap();
        assert!(missions_get(app.state()).now.is_none());
    });
}

#[test]
fn another_one_comes_round_and_round() {
    with_app(|app| {
        let easy = missions::all().iter().filter(|m| m.level == 0).count();
        let first = shown(app).id;
        let mut seen = vec![first.clone()];
        for _ in 1..easy {
            mission_pick(app.state(), None).unwrap();
            assert!(!seen.contains(&shown(app).id));
            seen.push(shown(app).id);
        }
        for _ in easy..missions::all().len() {
            mission_pick(app.state(), None).unwrap();
            assert!(!shown(app).ready);
        }
        assert_eq!(mission_pick(app.state(), None).unwrap().now, Some(first));
        assert!(mission_pick(app.state(), Some("no-such-one".into())).is_err());
    });
}

#[test]
fn the_player_says_which_places() {
    with_app(|app| {
        let places = |off: &[&str]| missions_places(app.state(), off.iter().map(|p| p.to_string()).collect()).unwrap();
        mission_pick(app.state(), Some("buenos-dias".into())).unwrap();
        // one of a place they don't want is not shown, though they picked it
        let left = places(&["casa", "mesa", "no-such-place"]);
        assert_eq!(left.places_off, ["casa", "mesa"]);
        for _ in missions::all() {
            assert!(!["casa", "mesa"].contains(&shown(app).place.as_str()));
            mission_pick(app.state(), None).unwrap();
        }
        assert!(places(&PLACES).now.is_none() && !places(&PLACES).propose);
        assert!(places(&[]).now.is_some());
    });
}

#[test]
fn home_brings_one_up_now_and_then_and_takes_no_for_an_answer() {
    with_app(|app| {
        let state = app.state();
        let propose = || missions_get(state).propose;
        assert!(!propose(), "somebody who has only just arrived");
        play_one_round(app);
        assert!(propose());

        // "Ahora no": a week of quiet, and then another one
        let first = shown(app).id;
        assert!(!missions_rest(state).unwrap().propose);
        assert_ne!(shown(app).id, first);
        days_pass(app, 6);
        assert!(!propose());
        days_pass(app, 1);
        assert!(propose());

        // one said: three days of quiet
        mission_done(state, shown(app).id, "so_so".into()).unwrap();
        assert!(!propose());
        days_pass(app, 3);
        assert!(propose());

        // however long it was left, it says nothing but "here is one"
        days_pass(app, 200);
        assert!(propose());

        let settings = settings_get(state);
        assert!(settings.missions_enabled, "on until it is switched off");
        settings_set(state, Settings { missions_enabled: false, ..settings }).unwrap();
        assert!(!propose() && missions_get(state).now.is_some(), "still there for who looks for one");
    });
}

#[test]
fn what_was_said_earns_the_same_however_it_went_and_can_be_written_about() {
    with_app(|app| {
        let state = app.state();
        for how in HOW {
            assert_eq!(mission_done(state, "que-rico".into(), how.into()).unwrap().xp, 40);
        }
        assert!(mission_done(state, "que-rico".into(), "badly".into()).is_err());
        assert!(mission_done(state, "no-such-one".into(), "well".into()).is_err());
        assert_eq!(profile_get(state).xp, 120);
        // no session, no review, no mark: but Spanish, and backed up
        assert_eq!((profile_get(state).sessions_total, count(app, "reviews"), count(app, "round_log")), (0, 0, 0));
        assert_eq!(stats_get(state).xp_per_week.last().unwrap().value, 120.0);
        assert!(!backup_folder(state).backups.is_empty());

        let diary = || missions_get(state).said;
        assert_eq!(diary().iter().map(|s| s.how.as_str()).collect::<Vec<_>>(), ["hard", "so_so", "well"]);
        assert_eq!(diary()[0].say.es, "¡Qué rico!");
        let id = diary()[0].id;
        said_note(state, id, "  Me ha dicho: ¿quieres más?\n".into()).unwrap();
        assert_eq!(diary()[0].note.as_deref(), Some("Me ha dicho: ¿quieres más?"));
        said_note(state, id, "x".repeat(2000)).unwrap();
        assert_eq!(diary()[0].note.as_ref().unwrap().len(), 500);
        said_note(state, id, " ".into()).unwrap();
        assert_eq!(diary()[0].note, None);
        // taking it out of the diary takes nothing away
        said_remove(state, id).unwrap();
        assert_eq!((diary().len(), profile_get(state).xp), (2, 120));
    });
}

#[test]
fn the_badges_come_with_the_first_and_the_tenth() {
    with_app(|app| {
        let badges = |done: LifeDone| done.new_badges.into_iter().map(|b| b.id).collect::<Vec<_>>();
        let say = || mission_done(app.state(), "que-rico".into(), "well".into()).unwrap();
        assert_eq!(badges(say()), ["first-mission"]);
        (0..8).for_each(|_| assert!(badges(say()).is_empty()));
        assert_eq!(badges(say()), ["missions-10"]);
        let perform = || piece_performed(app.state(), "la-mosca".into()).unwrap();
        assert_eq!(badges(perform()), ["performer"]);
        assert!(badges(perform()).is_empty());
        // 10 missions and two performances: 600 XP, and a level takes 500
        assert_eq!((profile_get(app.state()).xp, profile_get(app.state()).level), (600, 1));
    });
}

#[test]
fn what_cannot_be_saved_says_so_and_leaves_nothing_behind() {
    with_app(|app| {
        user(app, |conn| conn.execute_batch("CREATE TRIGGER full BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'full'); END;")).unwrap();
        assert!(mission_done(app.state(), "que-rico".into(), "well".into()).is_err());
        assert!(piece_performed(app.state(), "la-mosca".into()).is_err());
        assert_eq!((count(app, "said"), count(app, "finished"), count(app, "badges")), (0, 0, 0));
    });
}

fn line(es: &str, en: &str) -> PieceLine {
    PieceLine { say: Bilingual { es: es.into(), en: en.into() }, act: None }
}

#[test]
fn a_piece_keeps_how_far_the_player_got_with_it() {
    with_app(|app| {
        let state = app.state();
        let piece = || pieces_list(state).into_iter().find(|p| p.id == "la-mosca").unwrap();
        assert_eq!((piece().rehearsals, piece().least_help, piece().performed_at), (0, None, None));
        assert_eq!(piece_rehearsed(state, "la-mosca".into(), 1, 90_000).unwrap().xp, 15);
        assert_eq!((piece().rehearsals, piece().least_help), (1, Some(1)));
        // with more help again: the best stays
        piece_rehearsed(state, "la-mosca".into(), 0, i64::MAX).unwrap();
        assert_eq!((piece().rehearsals, piece().least_help), (2, Some(1)));
        piece_rehearsed(state, "la-mosca".into(), 99, -5).unwrap();
        assert_eq!((piece().rehearsals, piece().least_help, piece().performed_at), (3, Some(2), None));
        assert_eq!(profile_get(state).minutes_total, 21);
        piece_performed(state, "la-mosca".into()).unwrap();
        assert!(piece().performed_at.is_some() && piece().rehearsals == 3);
        assert!(piece_rehearsed(state, "no-such-one".into(), 0, 0).is_err());
        assert!(piece_performed(state, "own:1".into()).is_err());
    });
}

#[test]
fn the_player_writes_pieces_of_their_own() {
    with_app(|app| {
        let state = app.state();
        let ready = pieces::ready_made().len();
        let save = |id: Option<&str>, title: &str, lines| piece_save(state, id.map(String::from), title.into(), lines);
        let mine = save(None, "  Mi   brindis ", vec![line(" ¡Hola! ", "Hi!"), line("  ", "nothing"), line("¡Salud!\n", "")]).unwrap();
        assert_eq!((mine.title.es.as_str(), mine.own, mine.lines.len()), ("Mi brindis", true, 2));
        assert_eq!(mine.lines, [line("¡Hola!", "Hi!"), line("¡Salud!", "")]);
        piece_rehearsed(state, mine.id.clone(), 2, 1000).unwrap();

        // changing it keeps what they did with it
        let changed = save(Some(&mine.id), "Otro", vec![line("¡Salud!", "")]).unwrap();
        assert_eq!((changed.id.as_str(), changed.lines.len(), changed.rehearsals), (mine.id.as_str(), 1, 1));
        // one of Tilde's stays as it is, and what comes of it is new
        let copy = save(Some("presentarse"), "Así soy yo", vec![line("Me llamo Eva.", "")]).unwrap();
        assert!(copy.own && copy.id != mine.id);
        let ids: Vec<String> = pieces_list(state).into_iter().map(|p| p.id).collect();
        assert_eq!((ids.len(), &ids[..2]), (ready + 2, &[copy.id.clone(), mine.id.clone()][..]));

        piece_delete(state, copy.id.clone()).unwrap();
        assert!(piece_delete(state, "la-mosca".into()).is_err());
        assert!(save(Some(&copy.id), "Otro", vec![line("Hola", "")]).is_err());
        // a new one doesn't take over the number of one that is gone
        assert_ne!(save(None, "Nuevo", vec![line("Hola", "")]).unwrap().id, copy.id);
    });
}

#[test]
fn a_piece_that_cannot_be_kept_says_why() {
    with_app(|app| {
        let save = |title: &str, lines| piece_save(app.state(), None, title.into(), lines).err().unwrap_or_default();
        assert!(save(" ", vec![line("Hola", "")]).contains("título"));
        assert!(save("Uno", vec![line(" ", "Hi")]).contains("al menos una frase"));
        assert!(save(&"a".repeat(81), vec![line("Hola", "")]).contains("título"));
        assert!(save("Uno", vec![line(&"á".repeat(201), "")]).contains("muy larga"));
        assert!(save("Uno", (0..41).map(|_| line("Hola", "")).collect()).contains("caben 40"));
        assert_eq!(save("Uno", vec![line(&"á".repeat(200), "")]), "");
        assert_eq!(count(app, "pieces"), 1);
    });
}

#[test]
fn starting_over_clears_the_diary_and_the_pieces_after_a_copy() {
    with_app(|app| {
        let state = app.state();
        mission_done(state, "que-rico".into(), "well".into()).unwrap();
        missions_places(state, vec!["casa".into()]).unwrap();
        piece_save(state, None, "Uno".into(), vec![line("Hola", "")]).unwrap();
        progress_reset(state).unwrap();
        let missions = missions_get(state);
        assert!(missions.said.is_empty() && missions.places_off.is_empty());
        assert!(pieces_list(state).iter().all(|p| !p.own));
        let copy = backups_of_kind(app, "before-reset").remove(0).path;
        backup_restore(state, copy).unwrap();
        assert_eq!((missions_get(state).said.len(), pieces_list(state)[0].own), (1, true));
    });
}
