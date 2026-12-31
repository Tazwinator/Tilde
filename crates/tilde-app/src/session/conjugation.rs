//! The rounds that ask for a form of a verb, in the tenses that are open.
//!
//! They are not about the verb but about the tense, which has review dates
//! of its own: whoever writes "tuvieron" has shown that they know the
//! pretérito, not what "tener" means.

use super::ladder::Rung;
use super::{shuffle, GenCtx};
use crate::content::ContentDb;
use crate::deck::{self, Subject};
use crate::tenses::{self, Tense, TENSES};
use rusqlite::Connection;
use std::collections::HashSet;
use tilde_core::srt::strip_accents;
use tilde_core::types::{ConjRow, Round, WordCard};

/// Which verbs are asked about: the commonest, whose forms are worth knowing
/// by heart.
const COMMONEST: i64 = 100;

/// Verbs whose forms are not asked for by themselves. "Haber" is asked with
/// every perfecto, and with the others there is hardly a "yo" or a "tú": it
/// is things that happen, matter or please.
const NOT_ALONE: [&str; 7] = ["haber", "gustar", "encantar", "importar", "ocurrir", "suceder", "significar"];

/// Verbs nobody gives commands with.
const NO_COMMANDS: [&str; 5] = ["poder", "deber", "parecer", "querer", "saber"];

/// The persons a tense starts with, until it has stuck.
const FIRST_PERSONS: [&str; 3] = ["yo", "tú", "él/ella/usted"];

/// How well a tense has stuck, in days, before all its persons are asked.
const ALL_PERSONS: f64 = 4.0;

/// How many of the commonest verbs a check draws from when the player hasn't
/// met enough.
const CHECK_OTHERS: usize = 30;

/// How many questions a check has.
pub const CHECK_ROUNDS: usize = 5;

/// How many may go wrong in a check that is passed.
const CHECK_MISSES: i64 = 1;

/// Whether a check that is over was passed, from the answers that count: one
/// the player has taken back ("no ha sido culpa mía") doesn't.
pub fn check_passed(correct: i64, answered: i64) -> bool {
    // more than half of it was answered, and nearly all of that right
    correct * 2 > CHECK_ROUNDS as i64 && answered - correct <= CHECK_MISSES
}

/// The forms of a verb in a tense, by person.
fn forms(content: &ContentDb, verb: i64, tense: &Tense) -> Vec<ConjRow> {
    let table = content.conjugations(verb);
    if let Some(name) = tense.tables.first() {
        return table.into_iter().filter(|row| row.tense == *name && !row.person.is_empty()).collect();
    }
    // the perfecto: "haber" in the present and the participle
    let Some(participle) = table.into_iter().find(|row| row.tense == "participio") else { return Vec::new() };
    let haber = content.word_ids_by_lemma("haber").into_iter().flat_map(|id| content.conjugations(id));
    haber
        .filter(|row| row.tense == "presente")
        .map(|row| ConjRow { tense: tense.shown.into(), person: row.person, form: format!("{} {}", row.form, participle.form) })
        .collect()
}

fn asks_of(tense: &Tense, verb: &WordCard) -> bool {
    let verb = verb.lemma.as_str();
    !NOT_ALONE.contains(&verb) && (tense.key != "imperativo" || !NO_COMMANDS.contains(&verb))
}

fn round(content: &ContentDb, id: i64, verb: &WordCard, tense: &Tense, row: &ConjRow) -> (Round, &'static str) {
    // a command is given to "usted": to nobody else of "él/ella/usted"
    let person = match row.person.as_str() {
        "él/ella/usted" if tense.key == "imperativo" => "usted",
        "ellos/ellas/ustedes" if tense.key == "imperativo" => "ustedes",
        person => person,
    };
    (
        Round::Conjugation {
            id,
            word_id: verb.word_id,
            verb: verb.lemma.clone(),
            verb_en: verb.gloss_en.clone(),
            tense: tense.shown.into(),
            person: person.into(),
            answer: row.form.clone(),
            hint: hint(&row.form),
            twins: accent_twins(&row.form, &content.conjugations(verb.word_id)),
        },
        "conjugation",
    )
}

/// The first letter of each word, and how many more there are.
pub(super) fn hint(form: &str) -> String {
    let hidden = |word: &str| word.chars().enumerate().map(|(i, c)| if i == 0 { c } else { '_' }).collect::<String>();
    form.split(' ').map(hidden).collect::<Vec<_>>().join(" ")
}

/// The other forms in a verb's table that are written like `answer` but for
/// the accents: "hablo" for "habló". The player who writes one of those has
/// given another form, not misspelt this one.
pub(super) fn accent_twins(answer: &str, table: &[ConjRow]) -> Vec<String> {
    let bare = strip_accents(&answer.to_lowercase());
    let mut twins: Vec<String> = table
        .iter()
        .map(|row| row.form.to_lowercase())
        .filter(|form| *form != answer.to_lowercase() && strip_accents(form) == bare)
        .collect();
    twins.sort();
    twins.dedup();
    twins
}

/// The memory a player has of a tense's forms; none if it was never asked.
fn memory(user: &Connection, tense: &Tense) -> Option<deck::Card> {
    deck::load(user, &Subject::Item { kind: tenses::KIND, key: tense.key.into() }).unwrap_or_default()
}

/// Up to `n` rounds for an ordinary session, on verbs that have stuck. A
/// tense that is due, or that was never asked, comes before one that isn't.
pub(super) fn practice(ctx: &GenCtx, first_id: i64, n: usize) -> Vec<(Round, &'static str)> {
    let commonest = ctx.content.verbs(COMMONEST).into_iter();
    let mut verbs = shuffle(commonest.filter(|v| ctx.ladder.of(v.word_id) >= Rung::Make).collect());
    let open = shuffle(TENSES.iter().filter(|t| ctx.reader.open().has(t)).collect());
    let mut asked: Vec<(&Tense, Option<deck::Card>)> = open.into_iter().map(|t| (t, memory(ctx.user, t))).collect();
    asked.sort_by_key(|(_, card)| card.as_ref().is_some_and(|c| c.due_ts > deck::now()));
    let mut rounds = Vec::new();
    for (tense, card) in asked.iter().cycle().take(n) {
        let Some(at) = verbs.iter().position(|v| asks_of(tense, v)) else { continue };
        let verb = verbs.remove(at);
        let mut forms = forms(ctx.content, verb.word_id, tense);
        if card.as_ref().is_none_or(|c| c.stability < ALL_PERSONS) {
            forms.retain(|row| FIRST_PERSONS.contains(&row.person.as_str()));
        }
        if let Some(row) = shuffle(forms).first() {
            rounds.push(round(ctx.content, first_id + rounds.len() as i64, &verb, tense, row));
        }
    }
    rounds
}

/// The questions of a check ("Ya me lo sé"), for a player who has `met` these
/// words: a verb each, and each in another person. Their own verbs first; a
/// player who has only just installed Tilde may know the tense all the same,
/// and is asked about the commonest.
pub(super) fn check(content: &ContentDb, met: &HashSet<i64>, tense: &Tense) -> Vec<(Round, &'static str)> {
    let verbs = content.verbs(COMMONEST).into_iter().filter(|v| asks_of(tense, v));
    let (theirs, others): (Vec<_>, Vec<_>) = verbs.partition(|v| met.contains(&v.word_id));
    let others = shuffle(others.into_iter().take(CHECK_OTHERS).collect());
    let mut persons: Vec<String> = Vec::new();
    let mut rounds = Vec::new();
    for verb in shuffle(theirs).into_iter().chain(others) {
        if rounds.len() == CHECK_ROUNDS {
            break;
        }
        let forms = forms(content, verb.word_id, tense);
        if persons.is_empty() {
            persons = shuffle(forms.iter().map(|row| row.person.clone()).collect());
        }
        let Some(row) = persons.pop().and_then(|person| forms.into_iter().find(|row| row.person == person)) else { continue };
        rounds.push(round(content, rounds.len() as i64, &verb, tense, &row));
    }
    rounds
}
