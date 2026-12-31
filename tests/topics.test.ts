// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { shareText, switched, toCome, whatIsOn } from "../src/lib/topics.ts";

const topic = (key, on) => ({ key, icon: "•", title: { es: key, en: key }, own: false, on, total: 10, met: 0 });

test("switching one topic leaves the others as they are", () => {
  const topics = [topic("casa", true), topic("comida", false), topic("viajes", true)];
  assert.deepEqual(switched(topics, "comida"), ["casa", "comida", "viajes"]);
  assert.deepEqual(switched(topics, "casa"), ["viajes"]);
});

test("what is on fits in a line", () => {
  assert.equal(whatIsOn([topic("casa", false)]), null);
  assert.equal(whatIsOn([topic("casa", true), topic("comida", false), topic("viajes", true)]).es, "• casa · • viajes");
  assert.deepEqual(whatIsOn(["a", "b", "c", "d", "e"].map((key) => topic(key, true))), {
    es: "• a · • b · y 3 más",
    en: "• a · • b · and 3 more",
  });
  // one of the player's own has no other name
  assert.equal(whatIsOn([{ ...topic("mine", true), title: { es: "La oficina", en: "" } }]).en, "• La oficina");
});

test("the share is said in both languages", () => {
  assert.match(shareText("little").es, /una es de tus temas/);
  assert.match(shareText("half").es, /dos son de/);
  assert.match(shareText("most").en, /three are from/);
});

test("a word with a card has been met", () => {
  const words = [{ wordId: 1, inDeck: true }, { wordId: 2, inDeck: false }];
  const { next, met } = toCome({ topic: topic("casa", true), words, leftOut: [] });
  assert.deepEqual([next.map((w) => w.wordId), met.map((w) => w.wordId)], [[2], [1]]);
});
