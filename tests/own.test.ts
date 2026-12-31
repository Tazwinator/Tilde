// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { heardAs, ownForm, samePhrase, spanishOf, textOnList, toAdd, waiting } from "../src/lib/own.ts";

const word = (lemma, es = lemma, state = "waiting") => ({ id: 1, es, en: null, word: { wordId: 1, lemma }, state, addedAt: 0 });
const text = (es, state = "waiting") => ({ id: 2, es, en: "x", word: null, state, addedAt: 0 });
const found = (typed, rest = {}) => ({ text: typed, words: [], exact: false, phrases: [], parts: [], meaning: null, ...rest });

test("a word shows what was typed only where that is another word", () => {
  assert.equal(spanishOf(word("ir", "fuimos")), "ir");
  assert.equal(spanishOf(text("qué guay")), "qué guay");
  assert.equal(heardAs(word("ir", "fuimos")), "fuimos");
  assert.equal(heardAs(word("apetecer", "apetese")), "apetese");
  for (const typed of ["nevera", "Nevera", "la nevera", "La nevera."]) assert.equal(heardAs(word("nevera", typed)), null);
  assert.equal(heardAs(text("qué guay")), null);
});

test("a text is on the list however it is typed", () => {
  const list = [word("ir", "vamos"), text("¡Qué guay!")];
  for (const typed of ["qué guay", "que guay", "¡QUÉ GUAY!"]) assert.equal(textOnList(list, typed), list[1]);
  assert.equal(textOnList(list, "vamos"), null, "a word of the dictionary is no text");
  assert.equal(textOnList(list, "qué"), null);
});

test("only what has a meaning and has not come up yet waits", () => {
  assert.equal(waiting([word("ir"), text("a"), text("b", "no_meaning"), text("c", "learning"), text("d", "known")]), 2);
  assert.equal(waiting([word("ir"), { ...word("joder"), adult: true }]), 1);
});

test("a text can be kept unless the dictionary has it as a set phrase", () => {
  assert.equal(ownForm(found("sobremesa")), "open");
  assert.equal(ownForm(found("me apetece", { parts: [{}] })), "open");
  // a word that is there may still mean something else to them
  assert.equal(ownForm(found("casa", { exact: true, words: [{}] })), "folded");
  const phrase = { id: 1, es: "echar de menos", glossEn: "to miss" };
  assert.equal(ownForm(found("Echar de menos", { phrases: [phrase] })), null);
  assert.equal(samePhrase(found("echar de menos", { phrases: [phrase] })), phrase);
  // but one that only has it in it is a text of its own
  assert.equal(ownForm(found("te echo de menos", { phrases: [phrase] })), "open");
  for (const nothing of ["", "¿?", "123"]) assert.equal(ownForm(found(nothing)), null);
});

test("a note is looked up if it fits in the box", () => {
  assert.equal(toAdd(" qué\n va "), "/words?add=qu%C3%A9%20va");
  assert.equal(toAdd("a".repeat(121)), "/words?add=");
});
