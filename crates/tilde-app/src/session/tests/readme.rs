//! The README explains how Tilde picks what to ask, with pictures. What they
//! say is checked here against the code, so that a change to the rules can't
//! leave them behind: mend the picture, its description and the text beside it.

use super::super::ladder::{KNOWN_ALREADY, STUCK};
use super::*;
use crate::{day, db};

const README: &str = include_str!("../../../../../README.md");
const MEMORY: &str = include_str!("../../../../../docs/pictures/memory.svg");
const NEW_WORDS: &str = include_str!("../../../../../docs/pictures/new-words.svg");
const LADDER: &str = include_str!("../../../../../docs/pictures/ladder.svg");

/// That each of these says this.
fn assert_say(what: &str, places: &[(&str, &str)]) {
    for (name, text) in places {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(text.contains(what), "{name} should say \"{what}\"");
    }
}

/// Where a day and a chance are in the picture: 3.85 wide for each day, and 4
/// high for each one in a hundred.
fn point(day: f64, chance: f64) -> (f64, f64) {
    (48.0 + day * 3.85, 60.0 + (1.0 - chance) * 400.0)
}

/// That the line with this id in the picture goes through these points.
fn assert_line(id: &str, points: &[(f64, f64)]) {
    let drawn = MEMORY.split_once(&format!("id=\"{id}\" points=\"")).and_then(|(_, rest)| rest.split_once('"'));
    let drawn: Vec<f64> = drawn.map_or("", |(drawn, _)| drawn).split_whitespace().map(|n| n.parse().unwrap()).collect();
    let same = drawn.len() == points.len() * 2 && drawn.chunks(2).zip(points).all(|(at, (x, y))| (at[0] - x).abs() < 0.5 && (at[1] - y).abs() < 0.5);
    let points: String = points.iter().map(|(x, y)| format!("{x:.1} {y:.1} ")).collect();
    assert!(same, "docs/pictures/memory.svg: the line \"{id}\" should have points=\"{}\"", points.trim());
}

/// A word that is asked on the day it is due, and right each time: how likely
/// it is that it is still remembered, and the same if it is never asked again.
#[test]
fn the_picture_of_a_words_memory_is_what_fsrs_says() {
    const DAYS: f64 = 150.0;
    const WORD: deck::Subject = deck::Subject::Word(1);
    let user = db::in_memory();
    let (mut today, mut asked, mut never_again, mut gaps) = (0.0, Vec::new(), Vec::new(), Vec::new());
    while today < DAYS {
        deck::grade(&user, WORD, 3, None).unwrap();
        let card = deck::load(&user, &WORD).unwrap().unwrap();
        let memory = fsrs::MemoryState { stability: card.stability as f32, difficulty: card.difficulty as f32 };
        // from today on, with more points at the start, where it bends
        let line = |until: f64| {
            (0..=24).map(move |i| {
                let days = f64::from(i * i) / 576.0 * (until - today);
                point(today + days, fsrs::current_retrievability(memory, days as f32, fsrs::FSRS6_DEFAULT_DECAY).into())
            })
        };
        if gaps.is_empty() {
            never_again.extend(line(DAYS));
        }
        let gap = day::until(card.due_ts);
        asked.extend(line((today + gap as f64).min(DAYS)));
        gaps.push(gap);
        today += gap as f64;
        // on that day, an hour after it starts
        deck::AHEAD.set(deck::AHEAD.get() + card.due_ts - deck::now() + 3600.0);
    }
    assert_line("asked", &asked);
    assert_line("never-again", &never_again);

    let [first, second, third, fourth] = gaps[..] else { panic!("asked after {gaps:?} days: the picture has room for four") };
    for gap in &gaps {
        assert_say(&format!(">{gap} days</text>"), &[("memory.svg", MEMORY)]);
    }
    assert_say(&format!("after {first} days, then {second}, then {third}, then {fourth}"), &[("README.md", README), ("memory.svg", MEMORY)]);
    assert_say(&format!("for longer: {first} days, then {second}, then {third}."), &[("README.md", README)]);
    let aim = format!("{:.0}%", deck::DESIRED_RETENTION * 100.0);
    assert_say(&format!("At {aim} the word is due"), &[("README.md", README)]);
    assert_say(&format!("Time to ask: {aim} sure"), &[("memory.svg", MEMORY)]);
}

#[test]
fn the_picture_of_the_new_words_is_what_a_session_plans() {
    let new = |waiting| planned_new_words(SessionKind::Standard, &Load { learning: 1_000, due: waiting, ..Load::default() });
    let mut steps: Vec<(usize, usize)> = Vec::new();
    for waiting in 0..500 {
        if steps.last().is_none_or(|(_, words)| *words != new(waiting)) {
            steps.push((waiting, new(waiting)));
        }
    }
    let [(0, a), (from_b, b), (from_c, c), (from_none, 0)] = steps[..] else { panic!("the picture has other steps than {steps:?}") };
    let (to_a, to_b, to_c) = (from_b - 1, from_c - 1, from_none - 1);
    for waiting in [format!("0 to {to_a}"), format!("{from_b} to {to_b}"), format!("{from_c} to {to_c}"), format!("{from_none} or more")] {
        assert_say(&format!(">{waiting}</text>"), &[("new-words.svg", NEW_WORDS)]);
    }
    let questions = round_count(SessionKind::Standard);
    assert_say(&format!("a normal session of {questions} questions</text>"), &[("new-words.svg", NEW_WORDS)]);
    let both = [("README.md", README), ("new-words.svg", NEW_WORDS)];
    assert_say(&format!("session of {questions} questions"), &both);
    assert_say(&format!("up to {to_a} words"), &both);
    assert_say(&format!("{b} while {from_b} to {to_b} wait, {c} while {from_c} to {to_c} wait, and none from {from_none} on"), &both);
    assert_eq!(NEW_WORDS.matches("class=\"tilde\"").count(), a + b + c, "new-words.svg: a tile for each new word");
    assert_eq!(ENOUGH_FOR_A_DAY, 3, "README.md: \"after three questions in a day a word rests\"");
}

#[test]
fn the_picture_of_the_ladder_is_the_ladder() {
    let (make, say) = (Rung::Make.picked(), Rung::Say.picked());
    assert_eq!((Rung::Meet.picked(), Rung::Hear.picked()), (100, 100), "ladder.svg says \"all\" on the first two steps");
    for what in [format!(">Lasts {STUCK} days</text>"), format!(">Lasts {KNOWN_ALREADY} days</text>"), format!(">{make} in 100</text>"), format!(">{say} in 100</text>")] {
        assert_say(&what, &[("ladder.svg", LADDER)]);
    }
    let both = [("README.md", README), ("ladder.svg", LADDER)];
    assert_say(&format!("it should last {STUCK} days: write it and build sentences with it. Once it should last {KNOWN_ALREADY} days: say it aloud"), &both);
    assert_say(&format!("to {make} in 100, to {say} in 100"), &both[..1]);
    assert_say(&format!("on the third {make} times in 100, on the last {say} times in 100"), &both[1..]);
}
