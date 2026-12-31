//! Which words to teach next.

use crate::content::ContentDb;
use crate::reading::Reader;
use crate::topics::{self, Topic};
use tilde_core::types::{Bilingual, TopicShare, WordCard};

/// How far down the list of the commonest words to look for one that has a
/// sentence the player can read. Nearly all have one, so it is rarely far.
const WINDOW: usize = 40;

/// The words to teach, one after another: by frequency, but
/// - a word that has a sentence the player can read comes before the commoner
///   ones that have none yet, which get theirs once a few more words are met;
/// - every third is a noun or an adjective. The commonest words by far are
///   the ones that hold a sentence together ("de", "que", "no"), and with
///   those alone there is nothing to talk about.
///
/// If the player has topics on, some of the places are for those. Within a
/// topic it is the same: by frequency, but what can be read comes first.
pub struct NextWords {
    common: Vec<WordCard>,
    things: Vec<WordCard>,
    topics: Vec<Unmet>,
    /// How many more words there are to come, and how many from the topics.
    left: usize,
    of_topics: usize,
}

/// What there is to teach of a topic.
struct Unmet {
    /// "🏠 En casa", "At home"; one of the player's own has no English.
    name: Bilingual,
    words: Vec<WordCard>,
    /// How many of its words the player has met, of one.
    met: f64,
    taught: usize,
}

/// A word to teach.
pub struct Next {
    pub word: WordCard,
    /// The topic that brought it, if one did.
    pub topic: Option<Bilingual>,
}

impl NextWords {
    /// For a session that teaches `n` at most to a player who has met those
    /// that `reader` has.
    pub fn new(content: &ContentDb, reader: &Reader, n: usize) -> NextWords {
        let (common, things) = match n {
            0 => (Vec::new(), Vec::new()),
            _ => (content.new_candidates(WINDOW + n, reader.all_met()), content.new_things(WINDOW + n, reader.all_met())),
        };
        NextWords { common, things, topics: Vec::new(), left: n, of_topics: 0 }
    }

    /// The same for a player who has these topics on. Of topics that they are
    /// as far along in, the one given first has the first turn.
    pub fn with_topics(self, reader: &Reader, topics: Vec<Topic>, share: TopicShare) -> NextWords {
        let unmet = |topic: Topic| {
            let all = topic.words.len();
            let mut words = topic.words;
            words.retain(|word| !reader.has_met(word.word_id));
            let met = (all - words.len()) as f64 / all.max(1) as f64;
            let name = Bilingual { es: format!("{} {}", topic.icon, topic.title.es), en: if topic.own { String::new() } else { topic.title.en } };
            Unmet { name, words, met, taught: 0 }
        };
        let topics: Vec<Unmet> = topics.into_iter().map(unmet).filter(|topic| !topic.words.is_empty()).collect();
        let of_topics = if topics.is_empty() { 0 } else { topics::places(share, self.left, super::random()) };
        // the topics are something to talk about too
        let things = if of_topics * 3 >= self.left { Vec::new() } else { self.things };
        NextWords { things, topics, of_topics, ..self }
    }

    /// The next word, for a player who has met those that `reader` has now.
    /// `None` only when there is no word left to teach.
    pub fn next(&mut self, reader: &Reader) -> Option<Next> {
        // the two kinds take turns, as far as there are enough of both
        let of_topics = self.of_topics > 0 && self.of_topics * 2 >= self.left;
        self.left = self.left.saturating_sub(1);
        if of_topics {
            self.of_topics -= 1;
            if let Some(next) = self.of_a_topic(reader) {
                return Some(next);
            }
        }
        self.common.retain(|w| !reader.has_met(w.word_id));
        self.things.retain(|w| !reader.has_met(w.word_id));
        let thing = if reader.met() % 3 == 2 { ready(&self.things, reader) } else { None };
        // the very first word has no sentence, whichever it is
        let word = thing.or_else(|| ready(&self.common, reader)).or_else(|| self.common.first().cloned())?;
        Some(Next { word, topic: None })
    }

    /// A word of the topic whose turn it is: each has one before any has two,
    /// starting with the one that the player has met least of.
    fn of_a_topic(&mut self, reader: &Reader) -> Option<Next> {
        for topic in &mut self.topics {
            topic.words.retain(|w| !reader.has_met(w.word_id));
        }
        let left = self.topics.iter_mut().filter(|topic| !topic.words.is_empty());
        let topic = left.min_by(|a, b| a.taught.cmp(&b.taught).then(a.met.total_cmp(&b.met)))?;
        topic.taught += 1;
        let word = ready(&topic.words, reader).or_else(|| topic.words.first().cloned())?;
        Some(Next { word, topic: Some(topic.name.clone()) })
    }
}

/// The commonest of `words` that has a sentence the player can read.
fn ready(words: &[WordCard], reader: &Reader) -> Option<WordCard> {
    words.iter().take(WINDOW).find(|w| reader.could_meet(w.word_id)).cloned()
}

/// The first `n` words that a player who starts from nothing is taught, one
/// after another, if they open each tense when they are advised to. It is
/// what a story for so many words is written with.
#[cfg(test)]
pub fn first_words(content: &ContentDb, n: usize) -> Vec<WordCard> {
    use crate::tenses::{TenseSet, TENSES};
    let index = content.reading();
    let mut words: Vec<WordCard> = Vec::with_capacity(n);
    while words.len() < n {
        // until the next tense opens
        let (open, later): (Vec<_>, Vec<_>) = TENSES.iter().partition(|t| t.words as usize <= words.len());
        let open = open.iter().fold(TenseSet::NONE, |set, t| set.with(TenseSet::of(t.key)));
        let until = later.first().map_or(n, |t| n.min(t.words as usize));
        let mut reader = Reader::new(&index, words.iter().map(|w| w.word_id).collect(), open);
        let mut next = NextWords::new(content, &reader, until - words.len());
        while words.len() < until {
            let word = next.next(&reader).expect("the dictionary has more words than any level").word;
            reader.meet(word.word_id);
            words.push(word);
        }
    }
    words
}
