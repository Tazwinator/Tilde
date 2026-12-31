// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { bare, caught, inItsPlace } from "../src/lib/said.ts";

/** "Me *llamo Luis": what has a star wasn't understood. */
const said = (text) =>
  text.split(" ").map((w) => ({ text: w.replace("*", ""), understood: !w.startsWith("*"), instead: null }));

test("a sentence is shown word by word while at least half of it was understood", () => {
  assert.equal(caught(said("Hola, ¿cómo estás?")), "all");
  assert.equal(caught(said("Hola, ¿cómo *estás?")), "most");
  assert.equal(caught(said("Buenos *días")), "most");
  assert.equal(caught(said("Hola, *¿cómo *estás?")), "few");
  assert.equal(caught(said("*Hola")), "few");
});

test("a word is spoken and quoted without its punctuation", () => {
  assert.deepEqual(["«¿Cómo", "estás?»", "¡Ah...!", "20", "ex-novio,", "—"].map(bare), ["Cómo", "estás", "Ah", "20", "ex-novio", ""]);
});

test("what was heard instead is only told when it is known", () => {
  assert.match(inItsPlace({ text: "¿Este", understood: false, instead: "esta" }).es, /«Este».*«esta»/);
  const unclear = inItsPlace({ text: "llover.", understood: false, instead: null });
  assert.match(unclear.es, /«llover»/);
  assert.doesNotMatch(unclear.es + unclear.en, /null/);
});
