//! Which words to teach next.

use crate::content::ContentDb;
use crate::reading::Reader;
use tilde_core::types::WordCard;

/// How far down the list of the commonest words to look for one that has a
/// sentence the player can read. Nearly all have one, so it is rarely far.
const WINDOW: usize = 40;

/// The words to teach, one after another: by frequency, but
/// - a word that has a sentence the player can read comes before the commoner
///   ones that have none yet, which get theirs once a few more words are met;
/// - every third is a noun or an adjective. The commonest words by far are
///   the ones that hold a sentence together ("de", "que", "no"), and with
///   those alone there is nothing to talk about.
pub struct NextWords {
    common: Vec<WordCard>,
    things: Vec<WordCard>,
}

impl NextWords {
    /// For a session that teaches `n` at most to a player who has met those
    /// that `reader` has.
    pub fn new(content: &ContentDb, reader: &Reader, n: usize) -> NextWords {
        if n == 0 {
            return NextWords { common: Vec::new(), things: Vec::new() };
        }
        let look_at = WINDOW + n;
        NextWords {
            common: content.new_candidates(look_at, reader.all_met()),
            things: content.new_things(look_at, reader.all_met()),
        }
    }

    /// The next word, for a player who has met those that `reader` has now.
    /// `None` only when there is no word left to teach.
    pub fn next(&mut self, reader: &Reader) -> Option<WordCard> {
        self.common.retain(|w| !reader.has_met(w.word_id));
        self.things.retain(|w| !reader.has_met(w.word_id));
        let ready = |words: &[WordCard]| words.iter().take(WINDOW).find(|w| reader.could_meet(w.word_id)).cloned();
        let thing = if reader.met() % 3 == 2 { ready(&self.things) } else { None };
        // the very first word has no sentence, whichever it is
        thing.or_else(|| ready(&self.common)).or_else(|| self.common.first().cloned())
    }
}
