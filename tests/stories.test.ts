// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import {
  byLevel,
  createStopwatch,
  knownPercent,
  marksNewWords,
  numbered,
  rightAtOnce,
  spoken,
  storyState,
  storyToPropose,
  storyWaitsFor,
} from "../src/lib/stories.ts";

const story = (over = {}) => ({
  id: "s",
  title: { es: "Uno", en: "One" },
  about: { es: "Algo.", en: "Something." },
  level: 150,
  words: 200,
  known: 0.96,
  closedTenses: [],
  ready: true,
  finishedAt: null,
  ...over,
});
const early = (over = {}) => story({ known: 0.4, ready: false, ...over });

test("a story that was read stays read, whatever is known of it", () => {
  assert.equal(storyState(story()), "ready");
  assert.equal(storyState(early()), "later");
  assert.equal(storyState(early({ finishedAt: 1 })), "finished");
});

test("the share of known words never rounds up to the 95 % it takes", () => {
  assert.equal(knownPercent(story({ known: 0.9499 })), 94);
  assert.equal(knownPercent(story({ known: 0.95 })), 95);
  // 0.57 * 100 is 56.99999999999999
  assert.equal(knownPercent(story({ known: 0.57 })), 57);
  assert.equal(knownPercent(story({ known: 1 })), 100);
});

test("a story says what it waits for: words first, then tenses", () => {
  assert.equal(storyWaitsFor(story()), null);
  assert.match(storyWaitsFor(early({ closedTenses: ["futuro"] })).es, /conocer el 95\u00a0%/);
  const one = storyWaitsFor(story({ ready: false, closedTenses: ["pretérito"] }));
  assert.equal(one.es, "Tiene verbos en pretérito. Ese tiempo se abre en Gramática.");
  assert.equal(one.en, "It has verbs in the past. That tense opens in Gramática.");
  const more = storyWaitsFor(story({ ready: false, closedTenses: ["pretérito", "imperfecto", "futuro"] }));
  assert.equal(more.es, "Tiene verbos en pretérito, imperfecto y futuro. Esos tiempos se abren en Gramática.");
});

test("Home proposes the first story that is an easy read and wasn't read yet", () => {
  assert.equal(storyToPropose([story({ finishedAt: 1 }), early(), story({ id: "a" }), story({ id: "b" })]).id, "a");
  assert.equal(storyToPropose([early()]), null);
});

test("stories are listed by level", () => {
  const list = [story({ id: "a" }), story({ id: "b" }), story({ id: "c", level: 500 })];
  assert.deepEqual(byLevel(list).map((g) => [g.level, g.stories.map((s) => s.id)]), [[150, ["a", "b"]], [500, ["c"]]]);
});

test("new words are marked only in a text where they are few", () => {
  assert.equal(marksNewWords(story({ known: 0.8 })), true);
  assert.equal(marksNewWords(early()), false);
});

test("sentences and words are numbered through the whole story, and names are no words", () => {
  const piece = (text, wordId = null) => ({ text, wordId, note: null });
  const text = numbered([
    [{ es: "Luis vive.", en: "", pieces: [piece("Luis "), piece("vive", 7), piece(".")] }],
    [{ es: "Sí.", en: "", pieces: [piece("Sí", 8), piece(".")] }, { es: "No.", en: "", pieces: [piece("No", 9), piece(".")] }],
  ]);
  assert.deepEqual(text.map((p) => p.map((s) => s.n)), [[0], [1, 2]]);
  assert.deepEqual(text.flat().flatMap((s) => [...s.start, ...s.end].map((w) => w.n)), [null, 0, null, 1, null, 2, null]);
  assert.deepEqual(text[0][0].end.map((w) => w.text), ["vive", "."]);
});

test("only what was right at once counts", () => {
  assert.equal(rightAtOnce([{ missed: [], solved: true }, { missed: [2], solved: true }, { missed: [], solved: false }]), 1);
});

test("the voice doesn't get to see the dashes and quotes of the text", () => {
  assert.equal(spoken("—¿Eres tú, hijo?"), "¿Eres tú, hijo?");
  assert.equal(spoken("—Bien —dice—."), "Bien, dice.");
  assert.equal(spoken("—Claro que lo sé —dice ella—."), "Claro que lo sé, dice ella.");
  assert.equal(spoken("—¿Sí? —dice Luis—. Pero…"), "¿Sí? dice Luis. Pero…");
  assert.equal(spoken("Ella le dice «hijo», y Luis no."), "Ella le dice hijo, y Luis no.");
  assert.equal(spoken("Luis piensa: «¿Le pasa algo? ¿Está bien?»."), "Luis piensa: ¿Le pasa algo? ¿Está bien?");
  assert.equal(spoken("Luis vive solo."), "Luis vive solo.");
});

test("the stopwatch counts only while it runs", () => {
  let now = 1000;
  const watch = createStopwatch(() => now);
  now += 500;
  assert.equal(watch.ms(), 0);
  watch.run();
  now += 2000;
  watch.run(); // already running: nothing is lost
  assert.equal(watch.ms(), 2000);
  watch.pause();
  now += 60_000;
  watch.pause();
  assert.equal(watch.ms(), 2000);
  watch.run();
  now += 1000;
  assert.equal(watch.ms(), 3000);
});
