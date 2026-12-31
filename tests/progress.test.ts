// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// What the screens say about what the player can do by now.
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  ago, countedOn, mineFirst, nearest, shelves, slides, soFar, tiles, waitingForAnotherDay,
} from "../src/lib/progress.ts";

const DAY = 86_400;
const NOW = 1_000 * DAY;

/** A situation with a word for each letter: s(tuck), a(ssumed), f(resh), m(issing). */
const situation = (id, letters, since = null, closedTense = null) => {
  const states = { s: "stuck", a: "assumed", f: "fresh", m: "missing" };
  const words = [...letters].map((c, i) => ({ wordId: i, lemma: `${id}${i}`, state: states[c] }));
  const mine = closedTense === null && !/[fm]/.test(letters);
  const sentences = [{ es: `Una de ${id}.`, en: `One of ${id}.` }];
  return { id, title: { es: `hacer ${id}`, en: `do ${id}` }, sentences, words, closedTense, mine, since };
};

const read = (n, word = "casa", metDaysAgo = 3) => ({ es: `Frase ${n}.`, en: `Sentence ${n}.`, word, metDaysAgo });

const progress = (more = {}) => ({
  right: 0, stuck: 0, lasted: [], fresh: [], sentences: [], situations: [situation("a", "mm"), situation("b", "mmm")],
  gifts: 0, nextGift: 1, authors: [], ...more,
});

test("how long ago is said in the biggest unit that fits", () => {
  const said = [0, 1, 2, 13, 14, 20, 59, 60, 95, 729, 730, 1_200].map((days) => ago(days).es);
  assert.deepEqual(said, [
    "hoy", "ayer", "hace 2 días", "hace 13 días", "hace 2 semanas", "hace 2 semanas", "hace 8 semanas",
    "hace 2 meses", "hace 3 meses", "hace 24 meses", "hace 2 años", "hace 3 años",
  ]);
  assert.equal(ago(5).en, "5 days ago");
});

test("who hasn't answered anything yet is told how near the first thing is, and no number of theirs", () => {
  const [start, ...more] = slides(progress(), NOW);
  assert.equal(more.length, 0);
  assert.equal(start.title.es, "Tu español empieza aquí");
  assert.equal(start.note.es, "Con 2 palabras ya podrás hacer a.");
  assert.equal(start.sentence.es, "Una de a.");
  assert.deepEqual(tiles(progress()), []);
  assert.equal(waitingForAnotherDay(progress()), null);
});

test("the first right answers are not said to have stuck", () => {
  const today = progress({ right: 3, fresh: ["casa", "ser", "de"] });
  assert.deepEqual(slides(today, NOW)[0].words, ["casa", "ser", "de"]);
  assert.equal(slides(today, NOW)[0].title.es, "Ya has acertado 3 palabras");
  assert.deepEqual(tiles(today), []);
  assert.match(waitingForAnotherDay(today).es, /^Has acertado 3 palabras\. Otro día/);
  assert.match(waitingForAnotherDay(progress({ right: 1 })).es, /1 palabra\. .* si se te ha quedado/);
  assert.equal(waitingForAnotherDay(progress({ right: 3, stuck: 1 })), null);
});

test("a sentence is credited to the word that opened it, and to no answer if there was none", () => {
  const notes = [read(1), read(2, "de", 0), read(3, "ser", 1), read(4, null, null)].map(
    (sentence) => slides(progress({ sentences: [sentence] }), NOW)[0].note.es,
  );
  assert.deepEqual(notes, [
    "Gracias a «casa», que conociste hace 3 días.",
    "Gracias a «de», que has conocido hoy.",
    "Gracias a «ser», que conociste ayer.",
    "Con palabras que ya conocías.",
  ]);
});

test("a situation that is new today comes first, and the others between the sentences", () => {
  const situations = [
    situation("old", "s", NOW - 9 * DAY), situation("far", "mm"), situation("new", "ss", NOW - 3_600), situation("before", "a"),
  ];
  const all = slides(progress({ situations, sentences: [read(1), read(2), read(3)] }), NOW);
  assert.deepEqual(all.map((s) => s.sentence.es), [
    "Una de new.", "Frase 1.", "Una de old.", "Frase 2.", "Una de before.", "Frase 3.",
  ]);
  assert.deepEqual(all.map((s) => s.isNew), [true, false, false, false, false, false]);
  assert.deepEqual(mineFirst(situations).map((s) => s.id), ["new", "old", "before"]);
});

test("the numbers are the words that have stuck and the longest times, never a zero", () => {
  const lasted = [7, 30, 90].map((days, i) => ({ days, words: 20 - 5 * i }));
  assert.deepEqual(tiles(progress({ stuck: 42, lasted })).map((t) => [t.count, t.text.es]), [
    [42, "palabras se te han quedado"], [15, "llevan ya un mes contigo"], [10, "llevan ya tres meses contigo"],
  ]);
  assert.deepEqual(tiles(progress({ stuck: 1 })).map((t) => [t.count, t.text.es]), [[1, "palabra se te ha quedado"]]);
});

test("the nearest situation is the one with the least left to do", () => {
  const some = [situation("a", "ss", NOW), situation("b", "smm"), situation("c", "ssfa"), situation("d", "ss", null, "futuro"), situation("e", "mms")];
  assert.deepEqual(nearest(some, 9).map((s) => s.id), ["c", "b", "e", "d"]);
  assert.deepEqual(nearest(some, 1).map((s) => s.id), ["c"]);
  // a word that was right today is counted, and never said to have stuck
  assert.deepEqual(["mmm", "sfm", "sf", "ff"].map((letters) => soFar(situation("x", letters)).es), ["0 de 3 palabras", "2 de 3 palabras", "casi", "casi"]);
  assert.equal(soFar(some[3]).en, "almost");
});

test("a word that was only said to be known is named", () => {
  const said = ["ss", "sa", "saa", "aa", "saaaa"].map((letters) => countedOn(situation("x", letters))?.es ?? null);
  assert.deepEqual(said, [
    null, "Creemos que ya conocías «x1».", "Creemos que ya conocías «x1» y «x2».",
    "Son palabras que ya conocías.", "Algunas palabras ya las conocías.",
  ]);
  const family = situation("x", "saa");
  const named = (...lemmas) => {
    family.words = family.words.map((w, i) => ({ ...w, lemma: ["ser", ...lemmas][i] }));
    return countedOn(family).es;
  };
  assert.equal(named("madre", "hijo"), "Creemos que ya conocías «madre» e «hijo».");
  assert.equal(named("agua", "hielo"), "Creemos que ya conocías «agua» y «hielo».");
  assert.equal(countedOn(situation("x", "saa")).en, "We think you already knew “x1” and “x2”.");
});

test("every word that has stuck is on one shelf, and no shelf is empty", () => {
  const words = [400, 100, 90, 29, 7, 6, 1].map((days, wordId) => ({ wordId, lemma: `w${wordId}`, days }));
  assert.deepEqual(shelves(words).map((s) => [s.title.es, s.words.length]), [
    ["Un año o más", 1], ["Tres meses o más", 2], ["Una semana o más", 2], ["Menos de una semana", 2],
  ]);
  assert.deepEqual(shelves([]), []);
});
