// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// What the screens say about the verb tenses.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { checkResult, nextTense, TENSE_TEXTS, tenseState, tenseToPropose, waitingFor } from "../src/lib/tenses.ts";

// the tenses there are, in their order, as the backend has them
const rust = readFileSync(new URL("../crates/tilde-app/src/tenses.rs", import.meta.url), "utf8");
const TENSES = rust.slice(rust.indexOf("pub const TENSES"), rust.indexOf("];\n"));
const KEYS = [...TENSES.matchAll(/key: "([^"]+)"/g)].map((m) => m[1]);
const WORDS = [...TENSES.matchAll(/words: (\d+)/g)].map((m) => Number(m[1]));

const list = (wordsMet, open) => ({
  wordsMet,
  tenses: KEYS.map((key, i) => ({ key, open: open.includes(key), words: WORDS[i] })),
});

test("every tense has its texts, in both languages", () => {
  assert.equal(KEYS.length, 8);
  assert.deepEqual(Object.keys(TENSE_TEXTS), KEYS);
  for (const [key, texts] of Object.entries(TENSE_TEXTS)) {
    for (const text of [texts.name, texts.use, texts.example]) {
      assert.ok(text.es.trim() && text.en.trim() && text.es !== text.en, key);
    }
  }
});

test("the first tense that isn't open is the next one", () => {
  const some = list(500, ["presente", "perfecto", "futuro"]);
  const states = some.tenses.map((t) => tenseState(some, t));
  assert.deepEqual(states, ["open", "open", "next", "later", "open", "later", "later", "later"]);
  assert.equal(nextTense(some).key, "pretérito");
  assert.equal(nextTense(list(9, KEYS)), null);
});

test("Home proposes the next tense once there are words for it, and no other", () => {
  assert.equal(tenseToPropose(list(79, ["presente"])), null);
  assert.equal(tenseToPropose(list(80, ["presente"])).key, "perfecto");
  assert.equal(tenseToPropose(list(159, ["presente", "perfecto"])), null);
  assert.equal(tenseToPropose(list(5000, KEYS)), null);
});

test("a tense that isn't open says what it is waiting for", () => {
  const waiting = (words, open, key) => {
    const l = list(words, open);
    return waitingFor(l, l.tenses.find((t) => t.key === key)).es;
  };
  assert.equal(waiting(1, ["presente"], "perfecto"), "Es mejor esperar a tener unas 80 palabras. Ahora tienes 1 palabra.");
  assert.equal(waiting(23, ["presente"], "futuro"), "Es mejor esperar a tener unas 350 palabras. Ahora tienes 23 palabras.");
  assert.equal(waiting(900, ["presente"], "perfecto"), "Ya tienes bastantes palabras. ¡Es buen momento!");
  assert.equal(waiting(900, ["presente"], "futuro"), "Ya tienes bastantes palabras. Antes viene el pretérito perfecto.");
});

test("a check says how it went and what comes of it", () => {
  const passed = checkResult("futuro", true, 4);
  assert.match(passed.text.es, /^Ya tienes abierto el futuro\./);
  const failed = checkResult("futuro", false, 2);
  assert.notEqual(failed.title.es, passed.title.es);
  assert.match(failed.text.es, /^2 de 5\./);
  assert.match(failed.text.en, /^2 out of 5\./);
});
