//! A year in the life of a few players: with weeks away, with many mistakes,
//! from the top of the placement quiz, and with half an hour a day. What goes
//! wrong only after months shows here and nowhere else. (`progression` plays
//! a month and looks at every round; this looks at the whole.)
//!
//! What is asserted is what Tilde promises a player, not how it keeps it, so a
//! change to the scheduling should pass this as it is. If it doesn't, think
//! about the player before the number.
//!
//! The numbers in the messages (LEARN-02) are those of the review of December
//! 2026, which found these promises broken. How they came to be kept, and at
//! what price, is in `docs/STATUS.md` ("New words wait for reviews").

use super::*;
use std::sync::OnceLock;

/// Sits down once, for one normal session.
const ONE_SESSION: f64 = 0.1;

struct Player {
    /// How many of the commonest words they had when they started, as the
    /// placement quiz marks them.
    knows: usize,
    /// How many questions in 20 they get wrong.
    misses: usize,
    days: usize,
    /// How long they play on each day, the first being 0. The session in which
    /// the time runs out is played to its end; 0 minutes is a day off.
    minutes: fn(usize) -> f64,
}

/// What a day came to. `reviewed` and `asked` say how many times for each
/// word: a review is an answer that moves the word's next date, and being
/// asked is any question with the word in the leading part.
#[derive(Clone, Default)]
struct Day {
    /// Words due when the day began.
    waiting: usize,
    played: bool,
    minutes: f64,
    new: Vec<i64>,
    reviewed: HashMap<i64, usize>,
    asked: HashMap<i64, usize>,
}

/// About how long a round takes to play.
fn seconds(round_type: &str) -> f64 {
    match round_type {
        "article" => 5.0,
        "choice" | "listen" => 6.0,
        "review_card" => 7.0,
        "cloze" => 10.0,
        "write" => 11.0,
        "match" | "conjugation" | "speak" => 15.0,
        "build" => 18.0,
        "listen_type" => 20.0,
        _ => 8.0,
    }
}

fn play(player: &Player) -> Vec<Day> {
    // a voice that never comes: rounds may ask for one, and nothing is started
    let app = mock_app_speaking(|dir| tts::Tts::with_espeak(dir, dir.join("no-such-voice")));
    let state = app.state();
    let known: Vec<i64> = teachable(&app)[..player.knows].iter().map(|w| w.word_id).collect();
    user(&app, |conn| session::take_as_known(conn, &known)).unwrap();
    let mut diary = Vec::new();
    let mut answered = 0;
    for number in 0..player.days {
        // six in the evening
        let evening = day::in_days(i64::from(number > 0)) + 14.0 * 3600.0;
        deck::AHEAD.set(deck::AHEAD.get() + evening - deck::now());
        let (due, ..) = user(&app, |conn| deck::counts(conn, state.content.lock().unwrap().word_ids()));
        let mut today = Day { waiting: due as usize, ..Day::default() };
        let mut left = (player.minutes)(number) * 60.0;
        while left > 0.0 {
            today.played = true;
            let seconds = play_a_session(&app, player, &mut today, &mut answered);
            today.minutes += seconds / 60.0;
            left -= seconds;
        }
        diary.push(today);
    }
    diary
}

/// Plays one normal session, and says how many seconds it took.
fn play_a_session(app: &TestApp, player: &Player, today: &mut Day, answered: &mut usize) -> f64 {
    let state = app.state();
    let list = tenses_list(state);
    for tense in list.tenses.iter().filter(|t| !t.open && t.words <= list.words_met) {
        tense_open(state, tense.key.clone(), true).unwrap();
    }
    let start = super::super::session_start(state, SessionKind::Standard, Some(true));
    let (types, grades) = {
        let sessions = state.sessions.lock().unwrap();
        let session = &sessions[&start.session_id];
        (session.round_types.clone(), session.grades.clone())
    };
    for (i, round) in start.rounds.iter().enumerate() {
        match (&grades[i], round) {
            (_, Round::NewWord { word, .. }) => today.new.push(word.word_id),
            (Grades::One(deck::Subject::Word(word)), _) => *today.reviewed.entry(*word).or_default() += 1,
            (Grades::Pairs, _) => quizzed(round).into_iter().for_each(|word| *today.reviewed.entry(word).or_default() += 1),
            _ => {}
        }
        for word in quizzed(round) {
            *today.asked.entry(word).or_default() += 1;
        }
        *answered += 1;
        let right = matches!(round, Round::NewWord { .. } | Round::NewPhrase { .. }) || *answered * 7 % 20 >= player.misses;
        let quality = matches!(round, Round::ReviewCard { .. }).then_some(if right { 3 } else { 1 });
        submit(app, &start, i, right, 8000, quality).unwrap();
    }
    session_finish(state, start.session_id);
    types.iter().map(|kind| seconds(kind)).sum()
}

/// A normal session a day and 17 answers in 20 right, with three weeks away
/// in the summer and one at the end of the year.
fn a_year() -> &'static [Day] {
    static DIARY: OnceLock<Vec<Day>> = OnceLock::new();
    DIARY.get_or_init(|| {
        let minutes = |day| if matches!(day, 150..171 | 300..307) { 0.0 } else { ONE_SESSION };
        play(&Player { knows: 0, misses: 3, days: 365, minutes })
    })
}

/// Placed high, and then a normal session a day. 1,794 words are the most that
/// the quiz took as known until January 2027. It may be more now, but they are
/// asked about at the same pace, three a day at most.
fn placed_at_the_top() -> &'static [Day] {
    static DIARY: OnceLock<Vec<Day>> = OnceLock::new();
    DIARY.get_or_init(|| play(&Player { knows: 1_794, misses: 3, days: 200, minutes: |_| ONE_SESSION }))
}

/// Somebody who gets one in three wrong. After 100 days with a normal session
/// each they find time for half an hour a day.
fn many_mistakes() -> &'static [Day] {
    static DIARY: OnceLock<Vec<Day>> = OnceLock::new();
    DIARY.get_or_init(|| play(&Player { knows: 0, misses: 7, days: 105, minutes: |day| if day < 100 { ONE_SESSION } else { 30.0 } }))
}

/// How many words are asked in seven days of play, up to this one.
fn a_weeks_play(diary: &[Day], day: usize) -> usize {
    let played = diary[..day].iter().rev().filter(|d| d.played).take(7);
    played.map(|d| d.reviewed.len()).sum()
}

/// Every word that is taught is asked again on another day before it is
/// forgotten: nine in ten within a week of play.
fn check_new_words_come_back(diary: &[Day], from: usize, problem: &str) {
    let played: Vec<&Day> = diary.iter().filter(|d| d.played).collect();
    let taught = |days: std::ops::Range<usize>| -> (usize, usize) {
        let words: Vec<(usize, i64)> = days.flat_map(|day| played[day].new.iter().map(move |word| (day, *word))).collect();
        let back = words.iter().filter(|(day, word)| played[day + 1..day + 8].iter().any(|d| d.reviewed.contains_key(word))).count();
        (words.len(), back)
    };
    // month by month, or the good ones would hide the bad
    for month in (from..played.len() - 7).step_by(30) {
        let (words, back) = taught(month..(month + 30).min(played.len() - 7));
        assert!(back * 10 >= words * 9, "{problem}: of {words} words taught from day {month} on, {back} were asked again within a week");
    }
}

/// What waits can be played off in a week, by somebody who hasn't been away
/// in the last four.
fn check_reviews_never_pile_up(diary: &[Day], problem: &str) {
    for day in 28..diary.len() {
        if diary[day - 28..=day].iter().all(|d| d.played) {
            let (waiting, week) = (diary[day].waiting, a_weeks_play(diary, day));
            assert!(waiting <= week, "{problem}: {waiting} words wait on day {day}, and a week's play is {week}");
        }
    }
}

/// Half an hour is worth playing: something new, and not the same words over
/// and over. At most one question in four is about a word that has been asked
/// three times that day.
fn check_half_an_hour_has_enough_in_it(days: &[Day]) {
    for (n, today) in days.iter().enumerate() {
        let questions: usize = today.asked.values().sum();
        let again: usize = today.asked.values().map(|times| times.saturating_sub(3)).sum();
        assert!(again * 4 <= questions, "half an hour, day {n}: {again} of {questions} questions had been asked three times");
        assert!(today.new.len() >= 5, "half an hour, day {n}: {} new words", today.new.len());
    }
}

#[test]
fn a_word_taught_today_is_asked_again_this_week() {
    check_new_words_come_back(a_year(), 0, "LEARN-03");
}

#[test]
fn reviews_do_not_pile_up_in_a_year() {
    check_reviews_never_pile_up(a_year(), "LEARN-15");
}

#[test]
fn reviews_do_not_pile_up_with_many_mistakes() {
    check_reviews_never_pile_up(&many_mistakes()[..100], "LEARN-15");
}

#[test]
fn the_words_of_the_placement_quiz_do_not_fall_due_together() {
    let diary = placed_at_the_top();
    for day in 28..diary.len() {
        let (before, waiting, week) = (diary[day - 1].waiting, diary[day].waiting, a_weeks_play(diary, day));
        assert!(waiting <= before + week, "LEARN-02: {before} words wait on day {}, and {waiting} the day after", day - 1);
    }
    // nor do they stand in the way of the words that are taught then
    check_new_words_come_back(diary, 170, "LEARN-02");
}

/// A word that placement took for known by mistake is found out only if it is
/// reviewed: one in five within half a year.
#[test]
fn the_words_of_the_placement_quiz_are_asked_too() {
    let diary = &placed_at_the_top()[..180];
    let taught: HashSet<i64> = diary.iter().flat_map(|d| d.new.iter().copied()).collect();
    let reviewed: HashSet<i64> = diary.iter().flat_map(|d| d.reviewed.keys().copied()).collect();
    let placed = reviewed.difference(&taught).count();
    assert!(placed * 5 >= 1_794, "LEARN-05: {placed} of the 1794 words were reviewed in 180 days");
}

#[test]
fn half_an_hour_a_day_from_the_start() {
    let diary = play(&Player { knows: 0, misses: 3, days: 6, minutes: |_| 30.0 });
    check_half_an_hour_has_enough_in_it(&diary);
}

#[test]
fn half_an_hour_a_day_with_many_words_waiting() {
    check_half_an_hour_has_enough_in_it(&many_mistakes()[100..]);
}

/// What the year comes to in numbers, to compare one way of scheduling with
/// another. Run it with
/// `cargo test -p tilde-app --lib -- year::show --ignored --nocapture`.
#[test]
#[ignore = "prints numbers, and checks nothing"]
fn show() {
    let half_an_hour = || play(&Player { knows: 0, misses: 3, days: 60, minutes: |_| 30.0 });
    type Diary = fn() -> Vec<Day>;
    let players: [(&str, Diary); 4] = [
        ("a session a day", || a_year().to_vec()),
        ("one in three wrong", || play(&Player { knows: 0, misses: 7, days: 365, minutes: |_| ONE_SESSION })),
        ("placed at the top", || play(&Player { knows: 1_794, misses: 3, days: 365, minutes: |_| ONE_SESSION })),
        ("half an hour a day", half_an_hour),
    ];
    std::thread::scope(|threads| {
        for (name, diary) in players {
            threads.spawn(move || println!("{}", table(name, &diary())));
        }
    });
}

/// A diary, a line for each month.
fn table(name: &str, diary: &[Day]) -> String {
    let mut out = format!("{name}\n  days     waiting  new/day  asked/day  back in 7 days  minutes  most often");
    for (month, days) in diary.chunks(30).enumerate() {
        let from = month * 30;
        let played = days.iter().filter(|d| d.played).count().max(1);
        let new: usize = days.iter().map(|d| d.new.len()).sum();
        let asked: usize = days.iter().map(|d| d.reviewed.len()).sum();
        let taught: Vec<(usize, i64)> = (from..from + days.len()).flat_map(|day| diary[day].new.iter().map(move |word| (day, *word))).collect();
        let back = taught.iter().filter(|(day, word)| diary.iter().skip(day + 1).filter(|d| d.played).take(7).any(|d| d.reviewed.contains_key(word))).count();
        let most = days.iter().flat_map(|d| d.asked.values()).max().unwrap_or(&0);
        let waiting: Vec<usize> = days.iter().map(|d| d.waiting).collect();
        out += &format!(
            "\n  {from:>3}-{:<3}  {:>3}-{:<4} {:>7.1} {:>10.1} {:>9}/{:<5} {:>7.1} {most:>10}",
            from + days.len() - 1,
            waiting.iter().min().unwrap(),
            waiting.iter().max().unwrap(),
            new as f64 / played as f64,
            asked as f64 / played as f64,
            back,
            taught.len(),
            days.iter().map(|d| d.minutes).sum::<f64>() / played as f64,
        );
    }
    out
}
