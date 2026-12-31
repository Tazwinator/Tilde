// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { articleNote, fitWord, pillShape, posLabel, textSize } from "../src/lib/defs.ts";

test("long pill texts get a smaller font and a rounded box", () => {
  assert.equal(pillShape("¡Perfecto!"), "text-2xl rounded-full");
  assert.equal(pillShape("x".repeat(40)), "text-lg rounded-3xl");
  assert.equal(pillShape("x".repeat(120)), "text-base rounded-3xl");
});

test("the pill changes shape at the same lengths as the answer buttons change size", () => {
  for (const n of [28, 29, 60, 61]) {
    const text = "x".repeat(n);
    assert.ok(pillShape(text).startsWith(textSize(text) + " "), `${n} characters`);
  }
  assert.equal(pillShape("x".repeat(28)), "text-2xl rounded-full");
  assert.equal(pillShape("x".repeat(29)), "text-lg rounded-3xl");
  assert.equal(pillShape("x".repeat(60)), "text-lg rounded-3xl");
  assert.equal(pillShape("x".repeat(61)), "text-base rounded-3xl");
});

test("a noun says its gender, and other words only what they are", () => {
  assert.deepEqual(posLabel("noun", "f"), { es: "sustantivo femenino", en: "feminine noun" });
  assert.deepEqual(posLabel("noun", "m"), { es: "sustantivo masculino", en: "masculine noun" });
  assert.equal(posLabel("noun").es, "sustantivo");
  assert.equal(posLabel("verb", null).es, "verbo");
  // one that a new dictionary may bring
  assert.deepEqual(posLabel("algo"), { es: "algo", en: "algo" });
});

test("only a feminine noun that takes «el» gets a note", () => {
  assert.ok(articleNote({ article: "el", gender: "f" })?.es.includes("femenino"));
  assert.ok(articleNote({ article: "el", gender: "f" })?.en.includes("feminine"));
  for (const [article, gender] of [["la", "f"], ["el", "m"], ["el/la", "mf"], [null, null]]) {
    assert.equal(articleNote({ article, gender }), null, `${article} ${gender}`);
  }
});

test("a line is made to fit by its longest word", () => {
  assert.equal(fitWord("casa"), "--letters: 4");
  assert.equal(fitWord("on top of something; on oneself"), "--letters: 10");
  // letters, not the units a decomposed or a rare one is stored in
  assert.equal(fitWord("añón"), "--letters: 4");
  // never 0: the size is divided by it
  assert.equal(fitWord(""), "--letters: 1");
});
