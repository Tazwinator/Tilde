//! The placement quiz: its questions, and which words it takes as known.

use super::options::{options_for, Shown};
use super::shuffle;
use crate::content::ContentDb;
use crate::deck;
use rusqlite::Connection;
use std::collections::HashSet;
use tilde_core::types::{PlacementAnswer, PlacementItem, PlacementResult};

pub fn placement_items(content: &ContentDb) -> Vec<PlacementItem> {
    let bands = [40i64, 120, 350, 800, 1600, 2800, 4500, 6500, 9000, 11500];
    let mut items = Vec::new();
    for band in bands {
        let Some(w) = content.words_by_rank(band, 1).into_iter().next() else {
            continue;
        };
        // placement is asked in English, whatever the definitions setting
        let (options, answer_index) = options_for(content, &w, Shown::Meaning, "en");
        items.push(PlacementItem {
            word_id: w.word_id,
            lemma: w.lemma,
            options,
            answer_index,
            band: w.level,
        });
    }
    shuffle(items)
}

/// Placement never takes words past this rank as known. Its harder questions
/// are thousands of ranks apart and say little about the words between them;
/// and a word wrongly taken as known is never taught, while one wrongly left
/// costs the player a tap on its intro card.
pub(super) const PLACEMENT_MAX_CUT: i64 = 1800;

/// The rank below which placement takes every word as known, from the
/// answers as (rank of the word, right or wrong), commonest word first.
///
/// With four options a guess is right one time in four, so the number of
/// right answers says little; where they fall says more. Right answers count
/// up to the second miss: one slip is forgiven, but past two misses a right
/// answer is as likely a guess. Of those, the hardest may be a guess too, so
/// the cut is just past the second-hardest: that word was answered right,
/// and is known with the ones before it (it would otherwise be the first
/// word taught as new). A single right answer is no evidence of anything, so
/// then nothing is marked (a cut of 1).
pub(super) fn placement_cut(ranked: &[(i64, bool)]) -> i64 {
    let mut kept = Vec::new();
    let mut misses = 0;
    for &(rank, correct) in ranked {
        if correct {
            kept.push(rank);
        } else {
            misses += 1;
            if misses == 2 {
                break;
            }
        }
    }
    if kept.len() < 2 {
        return 1;
    }
    (kept[kept.len() - 2] + 1).min(PLACEMENT_MAX_CUT)
}

/// Works out the placement and saves it: every teachable word more frequent
/// than the cut becomes a known word. Up to a couple of thousand writes: the
/// caller runs it inside its transaction.
pub fn placement_result(
    user: &Connection,
    content: &ContentDb,
    answers: &[PlacementAnswer],
) -> rusqlite::Result<PlacementResult> {
    // by the word's rank, whatever order or band the questions came in; an
    // id asked twice counts once, one that isn't a word not at all
    let mut asked = HashSet::new();
    let mut ranked: Vec<(i64, bool)> = answers
        .iter()
        .filter(|a| asked.insert(a.word_id))
        .filter_map(|a| content.word(a.word_id).map(|w| (w.rank, a.correct)))
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    let cut = placement_cut(&ranked);

    // A word the player has met already is left alone: its card knows more
    // about it than ten questions do.
    let carded = deck::card_ids(user);
    let mut marked = 0i64;
    for id in content.teachable_below(cut) {
        if !carded.contains(&id) {
            deck::mark_known(user, id)?;
            marked += 1;
        }
    }
    // for the record; new words don't start from it (see `new_candidates`)
    crate::db::set_setting(user, "frontier_rank", &cut.to_string())?;
    let known = deck::counts(user, content.word_ids()).2;
    Ok(PlacementResult {
        frontier_rank: cut,
        words_marked_known: marked,
        cefr_estimate: cefr_estimate(known).to_string(),
    })
}

/// The level shown to the player, from how many words they know. Home and
/// the placement result both use it, so they can't disagree.
pub fn cefr_estimate(words_known: i64) -> &'static str {
    match words_known {
        0..=120 => "A1",
        121..=500 => "A2",
        501..=1200 => "B1",
        1201..=2200 => "B2",
        _ => "C1",
    }
}
