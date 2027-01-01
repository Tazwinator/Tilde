// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// The list of unfair questions in Ajustes, and what a miss asks about itself.
import { test } from "node:test";
import assert from "node:assert/strict";
import { describeDisputed, disputedAsText } from "../src/lib/disputed.ts";
import { reasonsFor } from "../src/lib/held.ts";

const disputed = (roundType, question, over = {}) => ({
  id: 1,
  at: 1_798_000_000,
  reason: "also_right",
  roundType,
  question: { type: roundType, id: 0, ...question },
  given: "lo que puse",
  ...over,
});

const OPTIONS = { options: ["house", "home", "dog"], answerIndex: 0 };

test("every kind of question reads as what was asked", () => {
  const asked = (type, q) => describeDisputed(disputed(type, q)).asked.es;
  assert.equal(asked("choice", { prompt: "casa", promptLang: "es", ...OPTIONS }), "¿Qué significa «casa»?");
  assert.equal(asked("choice", { prompt: "house", promptLang: "en", ...OPTIONS }), "¿Qué palabra significa «house»?");
  assert.equal(asked("listen", { es: "casa", ...OPTIONS }), "«casa», de oído");
  assert.equal(asked("listen_type", { answer: "Ella come." }), "Una frase, de oído");
  assert.equal(asked("build", { sentenceEn: "She eats.", answer: "Ella come." }), "She eats.");
  assert.equal(asked("cloze", { sentenceEs: "Ella ___.", sentenceEn: "She eats.", ...OPTIONS }), "Ella ___. · She eats.");
  assert.equal(asked("write", { meaning: "to eat", sentenceEs: "Quiero ___.", sentenceEn: "I want to eat.", answer: "comer" }), "Escribir «to eat» · Quiero ___.");
  assert.equal(asked("write", { meaning: "to eat", sentenceEs: null, sentenceEn: null, answer: "comer" }), "Escribir «to eat»");
  assert.equal(asked("article", { noun: "mano", gloss: "hand", article: "la" }), "¿«El» o «la»? ___ mano · hand");
  // a question about a set phrase has the shape of one about a word
  const phrase = { phrase: { es: "a veces", en: "sometimes" }, options: ["sometimes", "always"], answerIndex: 0 };
  assert.equal(asked("phrase", { type: "choice", prompt: "a veces", promptLang: "es", ...phrase }), "¿Qué significa «a veces»?");
  assert.equal(asked("phrase", { type: "cloze", sentenceEs: "___ canto.", sentenceEn: "Sometimes I sing.", ...phrase }), "___ canto. · Sometimes I sing.");
  assert.equal(asked("conjugation", { person: "yo", verb: "comer", tense: "presente", answer: "como" }), "yo ___ (comer · presente)");
  assert.equal(asked("match", { pairs: [{ es: "ahí", en: "there" }, { es: "aquí", en: "here" }] }), "ahí = there; aquí = here");
});

test("the answer Tilde wanted comes from the options or from the text", () => {
  const expected = (type, q) => describeDisputed(disputed(type, q)).expected;
  assert.equal(expected("choice", OPTIONS), "house");
  assert.equal(expected("build", { answer: "Ella come." }), "Ella come.");
  assert.equal(expected("article", { noun: "mano", article: "la" }), "la");
  assert.equal(expected("match", { pairs: [] }), null);
});

test("a question from another version of Tilde is shown as far as it goes", () => {
  for (const question of [{}, null, { options: "?", answerIndex: 9, pairs: [null, {}] }]) {
    for (const type of ["choice", "listen", "match", "cloze", "conjugation", "algo_nuevo"]) {
      const text = describeDisputed({ ...disputed(type, {}), question, given: null, reason: "otra" });
      assert.deepEqual(text.reason, { es: "otra", en: "otra" });
      assert.equal(text.expected, null);
      assert.equal(text.given, null);
    }
  }
});

test("a copied question has all it takes to look into it", () => {
  const d = disputed("choice", { prompt: "casa", promptLang: "es", ...OPTIONS }, { given: "home" });
  assert.equal(
    disputedAsText(d, "Elección", "30 dic 2026, 18:00"),
    "Elección · 30 dic 2026, 18:00 · Mi respuesta también vale\n¿Qué significa «casa»?\nOpciones: house / home / dog\nTilde esperaba: house\nMi respuesta: home",
  );
  const heard = disputed("listen_type", { answer: "Ella come." }, { reason: "not_heard", given: "" });
  assert.equal(disputedAsText(heard, "Dictado", "hoy"), "Dictado · hoy · No se oía bien\nUna frase, de oído\nTilde esperaba: Ella come.");
});

test("the reasons on offer fit the round", () => {
  const reasons = (type) => reasonsFor(type).map((r) => r.reason);
  assert.deepEqual(reasons("choice"), ["also_right", "slip"]);
  assert.deepEqual(reasons("listen"), ["also_right", "not_heard", "slip"]);
  assert.deepEqual(reasons("listen_type"), ["also_right", "not_heard", "slip"]);
  // the player graded that one
  assert.deepEqual(reasons("review_card"), []);
  // "No lo sé" was no answer that could be right, and nothing was typed
  const gaveUp = (type) => reasonsFor(type, true).map((r) => r.reason);
  assert.deepEqual(gaveUp("write"), ["slip"]);
  assert.deepEqual(gaveUp("listen_type"), ["not_heard", "slip"]);
  assert.match(reasonsFor("write", true).at(-1).label.es, /pulsar/);
  assert.match(reasonsFor("conjugation").at(-1).label.es, /escribir/);
  assert.match(reasonsFor("write").at(-1).label.es, /escribir/);
  assert.match(reasonsFor("match").at(-1).label.es, /pulsar/);
});
