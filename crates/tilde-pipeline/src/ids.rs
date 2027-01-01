//! Stable word ids.
//!
//! The app keys a player's progress by `words.id`, so an id has to mean the
//! same word in every build, whatever happens to the word list or its order.
//! `curation/word_ids.tsv` records the id of every lemma ever selected; a
//! build looks its lemmas up there and only new lemmas get new ids.

use std::collections::{HashMap, HashSet};
use std::path::Path;

const HEADER: &str = "\
# Stable word ids. The app's progress (cards, reviews, mined words) is keyed by
# these ids, so an id must never change or be reused once it has shipped.
# Written by the pipeline: one line per lemma ever selected, lemma<TAB>id,
# sorted by id. Lines are never removed; a lemma that leaves the list keeps
# its line, and gets its id back if it returns.
# Renaming a headword (same word): before the build that added the new lemma
# ships, put the new lemma on the old line and the old one behind the id, as
# in arrepentirse<TAB>2274<TAB>arrepentir, delete the line the build added,
# and rebuild. A build stops when a published word has another id here, or
# none, and nothing says that it was renamed.
";

#[derive(Debug, PartialEq)]
pub struct Registry {
    by_lemma: HashMap<String, i64>,
    /// id → the lemma it had before, for a headword that was renamed
    renamed: HashMap<i64, String>,
    next: i64,
}

impl Registry {
    /// `lemma<TAB>id` lines, with the lemma's former spelling behind the id of
    /// one that was renamed; `#` comments and blank lines are skipped. Anything
    /// else that doesn't parse is an error: guessing here would renumber words.
    pub fn parse(text: &str) -> Result<Registry, String> {
        let mut by_lemma = HashMap::new();
        let mut renamed = HashMap::new();
        let mut ids = HashSet::new();
        for (n, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let at = |what: &str| format!("line {}: {what}: {line:?}", n + 1);
            let (lemma, id, before) = match line.split('\t').collect::<Vec<_>>()[..] {
                [lemma, id] => (lemma, id, None),
                [lemma, id, before] => (lemma, id, Some(before)),
                _ => return Err(at("expected lemma<TAB>id")),
            };
            let id: i64 = id.parse().map_err(|_| at("id is not a number"))?;
            // "casa " is another lemma than "casa", which would lose its id
            let word = |w: &str| !w.is_empty() && w.trim() == w;
            if id < 1 || !word(lemma) || !before.is_none_or(word) {
                return Err(at("empty lemma, space around one, or id below 1"));
            }
            if !ids.insert(id) {
                return Err(at("id used twice"));
            }
            if by_lemma.insert(lemma.to_string(), id).is_some() {
                return Err(at("lemma listed twice"));
            }
            if let Some(before) = before {
                renamed.insert(id, before.to_string());
            }
        }
        let next = ids.iter().max().map_or(1, |max| max + 1);
        Ok(Registry {
            by_lemma,
            renamed,
            next,
        })
    }

    /// A missing registry is an error, not an empty one: starting over would
    /// give every word a new id.
    pub fn load(path: &Path) -> Result<Registry, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        Registry::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Whether every word of the `published` database still has the id it has
    /// there. If not, the cards and reviews of whoever plays would be about
    /// other words, so nothing may be built until the registry is mended.
    /// `assign` never changes a registered id, so this is all there is to ask,
    /// and it can be asked first.
    pub fn keeps_ids_of(&self, published: &[Listed]) -> Result<(), String> {
        let wrong: Vec<String> = published
            .iter()
            .filter(|w| self.by_lemma.get(&w.lemma) != Some(&w.id))
            .filter(|w| self.renamed.get(&w.id) != Some(&w.lemma))
            .map(|w| match self.by_lemma.get(&w.lemma) {
                Some(id) => format!("{} was {}, is {id}", w.lemma, w.id),
                None => format!("{} was {}, has no line", w.lemma, w.id),
            })
            .collect();
        if wrong.is_empty() {
            return Ok(());
        }
        const LISTED: usize = 20;
        let more = match wrong.len().saturating_sub(LISTED) {
            0 => String::new(),
            n => format!("\n  and {n} more"),
        };
        Err(format!(
            "curation/word_ids.tsv changes the id of {} published words, and players' progress \
             hangs on it. Nothing was built. Put the lines back (its header says how to rename a \
             word):\n  {}{more}",
            wrong.len(),
            wrong[..wrong.len().min(LISTED)].join("\n  ")
        ))
    }

    /// The registered words that are none of the `listed` ones, each with the
    /// word it is part of now, as far as `whole` knows. Whatever a player has
    /// done with the old one is the new one's then (see `moved.rs` of the app).
    pub fn merged(&self, listed: &[i64], whole: impl Fn(&str) -> Option<i64>) -> Vec<(i64, i64)> {
        let listed: HashSet<i64> = listed.iter().copied().collect();
        let mut merged: Vec<(i64, i64)> = (self.by_lemma.iter())
            .filter(|(_, id)| !listed.contains(id))
            .filter_map(|(lemma, id)| Some((*id, whole(lemma)?)))
            .collect();
        merged.sort_unstable();
        merged
    }

    /// Has the word ever been in the list?
    pub fn knows(&self, lemma: &str) -> bool {
        self.by_lemma.contains_key(lemma)
    }

    /// The id of each of `lemmas`, in order: its registered id, or the next
    /// unused one (then registered too).
    pub fn assign<'a>(&mut self, lemmas: impl IntoIterator<Item = &'a str>) -> Vec<i64> {
        lemmas
            .into_iter()
            .map(|lemma| {
                if let Some(id) = self.by_lemma.get(lemma) {
                    return *id;
                }
                let id = self.next;
                self.next += 1;
                self.by_lemma.insert(lemma.to_string(), id);
                id
            })
            .collect()
    }

    pub fn to_tsv(&self) -> String {
        let mut entries: Vec<(&String, &i64)> = self.by_lemma.iter().collect();
        entries.sort_by_key(|(_, id)| **id);
        let mut out = String::from(HEADER);
        for (lemma, id) in entries {
            match self.renamed.get(id) {
                Some(before) => out.push_str(&format!("{lemma}\t{id}\t{before}\n")),
                None => out.push_str(&format!("{lemma}\t{id}\n")),
            }
        }
        out
    }

    /// Written under a temporary name and renamed, like the database.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("tsv.tmp");
        std::fs::write(&tmp, self.to_tsv()).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("rename to {}: {e}", path.display()))
    }
}

/// A word as listed in a content database, with what its card shows.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub lemma: String,
    pub id: i64,
    pub rank: i64,
    pub gloss: String,
    pub article: Option<String>,
    pub definition: Option<String>,
    /// The first sentence it is shown in.
    pub example: Option<String>,
}

/// A word that players have cards of may not just vanish. Whoever takes one
/// out of the list says where it went: `merged` has it, or it is `excluded`
/// as no Spanish word at all.
pub fn none_lost(
    published: &[Listed],
    after: &[Listed],
    merged: &[(i64, i64)],
    excluded: impl Fn(&str) -> bool,
) -> Result<(), String> {
    let kept: HashSet<i64> = (after.iter().map(|w| w.id))
        .chain(merged.iter().map(|(id, _)| *id))
        .collect();
    let lost: Vec<&str> = published
        .iter()
        .filter(|w| !kept.contains(&w.id) && !excluded(&w.lemma))
        .map(|w| w.lemma.as_str())
        .collect();
    match lost.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "{} published words would be gone, and what players know of them with them. Nothing \
             was written. Put each in curation/merged.tsv, inflections.txt or exclude.txt: {}",
            lost.len(),
            lost.join(" ")
        )),
    }
}

/// What changed is listed for the words a person reads through before a
/// database is published: the commonest.
const REVIEW_RANK: i64 = 5000;

/// What a rebuild changes against the published database: which lemmas
/// entered and left, pairs that look like one word under a new headword,
/// which a person has to decide, and the commonest words whose gloss changed.
pub fn report(before: &[Listed], after: &[Listed]) -> String {
    let old: HashMap<&str, &Listed> = before.iter().map(|w| (w.lemma.as_str(), w)).collect();
    let new: HashMap<&str, &Listed> = after.iter().map(|w| (w.lemma.as_str(), w)).collect();
    let entered: Vec<&Listed> = after
        .iter()
        .filter(|w| !old.contains_key(w.lemma.as_str()))
        .collect();
    let left: Vec<&Listed> = before
        .iter()
        .filter(|w| !new.contains_key(w.lemma.as_str()))
        .collect();

    let line = |w: &Listed| {
        format!(
            "    {} (id {}, rank {}): {}\n",
            w.lemma, w.id, w.rank, w.gloss
        )
    };
    let mut out = format!(
        "word list against the published database: {} kept, {} entered, {} left\n",
        after.len() - entered.len(),
        entered.len(),
        left.len()
    );
    for (title, list) in [("entered", &entered), ("left", &left)] {
        if !list.is_empty() {
            out.push_str(&format!("  {title}:\n"));
            list.iter().for_each(|w| out.push_str(&line(w)));
        }
    }
    let renames: Vec<(&Listed, &Listed)> = left
        .iter()
        .flat_map(|l| entered.iter().map(move |e| (*l, *e)))
        .filter(|(l, e)| {
            format!("{}se", e.lemma) == l.lemma
                || format!("{}se", l.lemma) == e.lemma
                || (!l.gloss.is_empty() && l.gloss == e.gloss)
        })
        .collect();
    if !renames.is_empty() {
        out.push_str(
            "  possibly the same word under a new headword (see word_ids.tsv on renaming):\n",
        );
        for (l, e) in renames {
            out.push_str(&format!(
                "    {} (id {}) -> {} (id {})\n",
                l.lemma, l.id, e.lemma, e.id
            ));
        }
    }
    let both: Vec<(&Listed, &Listed)> = after
        .iter()
        .filter(|w| w.rank <= REVIEW_RANK)
        .filter_map(|w| Some((*old.get(w.lemma.as_str())?, w)))
        .collect();
    type Shown = fn(&Listed) -> Option<&str>;
    let shown: [(&str, Shown); 4] = [
        ("meanings", |w| Some(&w.gloss)),
        ("articles", |w| w.article.as_deref()),
        ("Spanish definitions", |w| w.definition.as_deref()),
        ("first examples", |w| w.example.as_deref()),
    ];
    for (what, of) in shown {
        let changed: Vec<&(&Listed, &Listed)> =
            both.iter().filter(|(o, w)| of(o) != of(w)).collect();
        if !changed.is_empty() {
            out.push_str(&format!(
                "  {what} changed in the top {REVIEW_RANK}: {}\n",
                changed.len()
            ));
        }
        for (o, w) in changed {
            out.push_str(&format!(
                "    {} (id {}, rank {}): {} -> {}\n",
                w.lemma,
                w.id,
                w.rank,
                of(o).unwrap_or("none"),
                of(w).unwrap_or("none")
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(lemma: &str, id: i64, rank: i64, gloss: &str) -> Listed {
        Listed {
            lemma: lemma.to_string(),
            id,
            rank,
            gloss: gloss.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn report_lists_what_entered_left_and_looks_renamed() {
        let before = [
            listed("casa", 1, 1, "house"),
            listed("arrepentirse", 2, 2, "to repent"),
            listed("bob", 3, 3, "bob haircut"),
        ];
        let after = [
            listed("casa", 1, 1, "house"),
            listed("fuera", 5, 2, "outside"),
            listed("arrepentir", 4, 3, "to regret"),
        ];
        let text = report(&before, &after);
        assert!(text.contains("1 kept, 2 entered, 2 left"), "{text}");
        assert!(text.contains("fuera (id 5, rank 2): outside"), "{text}");
        assert!(text.contains("bob (id 3, rank 3)"), "{text}");
        assert!(
            text.contains("arrepentirse (id 2) -> arrepentir (id 4)"),
            "{text}"
        );
    }

    #[test]
    fn a_registry_that_moves_a_published_id_stops_the_build() {
        let published = [
            listed("casa", 1, 1, "house"),
            listed("arrepentirse", 2, 2, "to repent"),
            listed("bob", 3, 3, "bob haircut"),
        ];
        let check = |tsv: &str| Registry::parse(tsv).unwrap().keeps_ids_of(&published);
        // new words, and words no longer in the database, are no matter
        let good = "casa\t1\narrepentirse\t2\nbob\t3\nfuera\t4\n";
        assert_eq!(check(good), Ok(()));
        // a line lost, as when two branches that both add words are merged
        let lost = check("arrepentirse\t2\nbob\t3\n").unwrap_err();
        assert!(lost.contains("the id of 1 published words"), "{lost}");
        assert!(lost.contains("casa was 1, has no line"), "{lost}");
        // two swapped, and one word's id given to another
        let swapped = check("casa\t3\narrepentirse\t2\nbob\t1\n").unwrap_err();
        assert!(swapped.contains("casa was 1, is 3"), "{swapped}");
        assert!(swapped.contains("bob was 3, is 1"), "{swapped}");
        assert!(check("casa\t1\narrepentir\t2\nbob\t3\n").is_err());
        // unless the line says that it is the same word
        let renamed = "casa\t1\narrepentir\t2\tarrepentirse\nbob\t3\n";
        assert_eq!(check(renamed), Ok(()));
        assert!(check("casa\t1\narrepentir\t2\tcasa\nbob\t3\n").is_err());
    }

    #[test]
    fn report_lists_changed_glosses() {
        let before = [
            listed("patata", 2320, 2320, "piece of rubbish"),
            listed("casa", 1, 1, "house"),
            listed("acatar", 11999, 5001, "to obey"),
        ];
        let after = [
            listed("casa", 1, 1, "house"),
            listed("patata", 2320, 2320, "potato; piece of rubbish"),
            // past the range a person reads through
            listed("acatar", 11999, 5001, "to comply with, to obey"),
        ];
        let text = report(&before, &after);
        assert!(
            text.contains("  meanings changed in the top 5000: 1\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "    patata (id 2320, rank 2320): piece of rubbish -> potato; piece of rubbish\n"
            ),
            "{text}"
        );
        assert!(!text.contains("acatar"), "{text}");
        assert!(!text.contains("casa"), "{text}");
        assert!(!text.contains("articles changed"), "{text}");
    }

    #[test]
    fn report_lists_what_else_changed_on_a_card() {
        let word = |article: &str, definition: Option<&str>, example: &str| Listed {
            article: Some(article.into()),
            definition: definition.map(String::from),
            example: Some(example.into()),
            ..listed("pijama", 1, 900, "pyjamas")
        };
        let before = [word("la", None, "La pijama es azul.")];
        let after = [word("el", Some("Ropa para dormir"), "Me pongo el pijama.")];
        let text = report(&before, &after);
        for line in [
            "  articles changed in the top 5000: 1\n    pijama (id 1, rank 900): la -> el\n",
            "    pijama (id 1, rank 900): none -> Ropa para dormir\n",
            "    pijama (id 1, rank 900): La pijama es azul. -> Me pongo el pijama.\n",
        ] {
            assert!(text.contains(line), "{text}");
        }
        assert!(!text.contains("meanings changed"), "{text}");
    }

    #[test]
    fn what_players_know_of_a_word_has_to_go_somewhere() {
        let listed = |lemma: &str, id: i64| Listed {
            lemma: lemma.into(),
            id,
            ..Listed::default()
        };
        let registry = Registry::parse("éste\t1\neste\t2\ncasa\t3\nzas\t4\n").unwrap();
        // "éste" is no word of its own any more, and belongs to "este"
        let whole = |old: &str| (old == "éste").then_some(2);
        let merged = registry.merged(&[2, 3], whole);
        assert_eq!(merged, [(1, 2)]);
        let published = [listed("éste", 1), listed("este", 2), listed("casa", 3)];
        let after = [listed("este", 2), listed("casa", 3)];
        assert!(none_lost(&published, &after, &merged, |_| false).is_ok());
        // gone, and nobody said where to
        let lost = none_lost(&published, &after[..1], &merged, |_| false).unwrap_err();
        assert!(lost.contains("casa") && !lost.contains("éste"), "{lost}");
        // unless it is a word nobody should have learned
        assert!(none_lost(&published, &after[..1], &merged, |w| w == "casa").is_ok());
    }

    #[test]
    fn registered_lemmas_keep_their_ids_when_ranks_shift() {
        let mut r = Registry::parse("a\t1\nb\t2\nc\t3\n").unwrap();
        assert_eq!(r.assign(["c", "a", "d"]), [3, 1, 4]);
        // "b" left the list but keeps its line, so it gets 2 back if it returns
        assert!(r.to_tsv().contains("\nb\t2\n"));
        assert_eq!(r.assign(["b", "d"]), [2, 4]);
    }

    #[test]
    fn retired_ids_are_never_reused() {
        let mut r = Registry::parse("a\t1\nb\t5\n").unwrap();
        assert_eq!(r.assign(["c", "e"]), [6, 7]);
    }

    #[test]
    fn accents_and_case_make_different_lemmas() {
        let mut r = Registry::parse("papa\t1\n").unwrap();
        assert_eq!(r.assign(["papá", "Papa", "papa"]), [2, 3, 1]);
    }

    #[test]
    fn parse_rejects_bad_registries() {
        for bad in [
            "a 1\n",
            "a\t0\n",
            "a\tx\n",
            "\t3\n",
            "a\t1\na\t2\n",
            "a\t1\nb\t1\n",
            "a \t1\n",
            "a\t1\t\n",
            "a\t1\tb\tc\n",
        ] {
            assert!(Registry::parse(bad).is_err(), "accepted {bad:?}");
        }
        let r = Registry::parse("# comment\n\na\t4\n").unwrap();
        assert_eq!(r.next, 5);
        assert_eq!(Registry::parse("").unwrap().next, 1);
    }

    #[test]
    fn tsv_round_trips_sorted_by_id() {
        let mut r = Registry::parse("b\t7\tbe\na\t2\n").unwrap();
        r.assign(["c"]);
        let tsv = r.to_tsv();
        let lines: Vec<&str> = tsv.lines().filter(|l| !l.starts_with('#')).collect();
        assert_eq!(lines, ["a\t2", "b\t7\tbe", "c\t8"]);
        assert_eq!(Registry::parse(&tsv).unwrap(), r);
    }

    #[test]
    fn the_committed_registry_parses() {
        let r = Registry::parse(include_str!("../curation/word_ids.tsv")).unwrap();
        assert!(r.by_lemma.len() >= 12_000);
        assert_eq!(r.by_lemma["de"], 1);
    }
}
