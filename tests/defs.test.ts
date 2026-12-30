// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { articleNote, pillShape, posLabel, textSize } from "../src/lib/defs.ts";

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
  assert.equal(posLabel("noun", "f"), "sustantivo femenino");
  assert.equal(posLabel("noun", "m"), "sustantivo masculino");
  assert.equal(posLabel("noun"), "sustantivo");
  assert.equal(posLabel("verb", null), "verbo");
});

test("only a feminine noun that takes «el» gets a note", () => {
  assert.ok(articleNote({ article: "el", gender: "f" })?.includes("femenino"));
  for (const [article, gender] of [["la", "f"], ["el", "m"], ["el/la", "mf"], [null, null]]) {
    assert.equal(articleNote({ article, gender }), null, `${article} ${gender}`);
  }
});
