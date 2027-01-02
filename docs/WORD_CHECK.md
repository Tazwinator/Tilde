# How the words are checked

Whoever writes a meaning by hand can be wrong and sure of it, and so can
whoever reads it over after having written it. Until January 2027 all the
corrections of the word data were written and checked by one reader. A native
speaker then played one 18+ session and found a wrong word in it. So now
nothing gets into `content.db` on one reader's word: the build has two guards,
and they stop it.

## The two guards

**1. Every meaning written by hand has a source** (`backing.rs`). A row of
`curation/glosses.tsv` has to be found, meaning by meaning, in

- the English Wiktionary, in a sense of that word,
- or the Spanish one, among its translations,
- or the sentences on Tatoeba, where people translated the word so.

A program looks. What it finds in none of them needs a row in
`curation/backing.tsv` that says who else has it: a dictionary sense that says
the same in other words, another dictionary, a collection of translations.
Without a row the build stops, and it stops too when a row is no longer needed.
Somebody who finds no source can still write "judgement" there. Then the build
report counts it, and everybody can see what rests on nothing but that. There is
none at the moment, and it should stay so: change the wording to what the
dictionaries say instead.

This guard knows whether somebody else says so, not whether it is the
everyday meaning, or the first one to teach. That is what reading is for.

**2. Everything a player sees was read, by two who don't know of each other**
(`read.rs`). `curation/read_cards.tsv` and `curation/read_sentences.tsv` hold a
mark of every text that was read and found right: twelve characters worked out
from the text itself. Change one letter of a meaning, and its mark is another
one, which nobody has read.

- A word, a set phrase or a pair of synonyms that nobody has read stops the
  build. Its mark is of all that the app shows of it: article, part of speech,
  18+ and Latin America marks, English and Spanish.
- A sentence that nobody has read is left out, and so is one that a reader
  found wrong. Another takes its place if one was read.
- The test `everything_in_the_database_was_read` holds the finished database
  against the same lists.

## Reading what is new

A change to `curation/`, or newer sources, leaves something unread.

1. **Let it in for a trial**, and have it written out:

   ```sh
   cargo run --release -p tilde-pipeline -- --out /tmp/content.db --unread /tmp/unread
   ```

   `cards.tsv` and `sentences.tsv` in that folder have what is to be read, with
   an empty last column. `backing.tsv` has the meanings without a source.

2. **Two read it**, each alone: people, or two different models, because one
   model overlooks the same thing twice. In January 2027 they were Claude Sonnet and
   Claude Opus. None of them wrote any of it. Give them what the sources say
   about each word beside it, and the questions below.

   **Hide mistakes among it**, about one in ten for a handful of words, one in a
   hundred for thousands of sentences: another word's meaning, the first two
   meanings swapped, *la* for *el*, the English of a sentence that is nearly
   the same. Say that some are wrong, and not how many. Who finds fewer than
   nine in ten of them hasn't read carefully, and somebody else reads that part
   again. This is the only way to know what "found nothing wrong" is worth.

3. **Decide.** A sentence goes when either objects: there are others. For a
   word or a phrase, look up who is right, correct it in `curation/`, and have
   the correction read like anything else. Nothing is right because it was
   corrected: of the first 2,284 corrections, a new reader doubted 15.

4. **Write the verdicts in the last column**: `ok`, or for a sentence
   `english`, `spanish`, `latam` or `unfit`. Leave it empty for what was
   corrected. Then take them in:

   ```sh
   cargo run --release -p tilde-pipeline -- --read /tmp/unread
   ```

5. **Again from step 1**, until the trial writes nothing out. Sentences that go
   bring in others that nobody has read, each time fewer.

### What the readers are asked

The learner is an adult from Britain who learns the Spanish of Spain.

| | Wrong is | Not wrong is |
| --- | --- | --- |
| **Word** | a meaning it doesn't have, or only in Latin America, or hardly ever; not the commonest first; an everyday one missing; a definition of something else, or of nothing; the wrong article, part of speech or 18+ mark; not a word to learn | being short; plain words instead of a dictionary's; a matter of taste |
| **Set phrase** | the same, and an example that isn't the phrase, or uses it in another meaning | a dull example |
| **Synonyms** | taking one for the other would usually be a mistake, comic or rude | a difference in strength or tone |
| **Sentence** | `english`: the English says something else. `spanish`: a mistake, or what no native speaker would say. `latam`: right, but not in Spain. `unfit`: it teaches nothing, or is about a real horror | a free translation that is faithful; dull, odd or dark; American English |

A `latam` sentence may be shown with a word that is itself from there: for
those, and only those, it is `ok`.

## The check of January 2027

The player asked for it before the corrected words were published: who says
that they are right, besides the one who wrote them? The readers were Claudes of
two kinds, who knew nothing of each other nor of who had written what.

**Were the readers awake?** How many of the hidden mistakes they found:

| | Hidden | First reader | Second reader | Either |
| --- | --- | --- | --- | --- |
| Words | 406 | 381 | 386 | 391 |
| Set phrases | 79 | 79 | 79 | 79 |
| Synonyms | 90 | | | 85 |
| Sentences | 450, and 636 others for the second | 433 | 619 | |

**What did they find?** The first round, of everything there was:

| | Read | What came of it |
| --- | --- | --- |
| Words | 13,184 | 10,579 found right by both. 2,605 had an objection: an editor corrected 2,284 words, took 295 out and kept the others. Most of it was in the Spanish definitions (1,816); 1,217 English lines changed |
| Set phrases | 1,284 | 130 with an objection, mostly to the example |
| Synonyms | 1,966 pairs | 260 out |
| Sentences | 78,900, those of the later rounds too | 14,600 out: a mistake, a calque, Latin American, or an English that says something else |

What was corrected, and the sentences that came in for those that went, were read
in the same way, again and again until hardly anything new came in. In the last round
two sentences in three were no good, so the bottom of the barrel is reached: nobody
has read the 178,000 that are left, and they stay out.

**Who else says so?** Of the 13,347 meanings written by hand:

| Source | Meanings |
| --- | --- |
| The English Wiktionary | 9,731 |
| The Spanish one, among its translations | 281 |
| Translations on Tatoeba | 703 |
| Other dictionaries and collections of translations, found by a program | 1,419 |
| A Wiktionary sense that says it in other words, matched by a reader, who refused 77 of 80 made-up ones | 1,008 |
| Looked up one by one: Larousse, SpanishDict, the RAE and others | 205 |
| Our own judgement alone | 0 |

Before the corrections, 1,054 of 11,322 were in none of the first three. The last 47,
for which nobody had a source, were found after all or reworded to what the
dictionaries say.
