// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// The letters that an English keyboard lacks: a button for each, and an
// apostrophe after the plain letter.
import { test } from "node:test";
import assert from "node:assert/strict";
import { LETTERS, markBefore, marked, write } from "../src/lib/letters.ts";

/** a text field as far as letters.ts knows one, with the cursor where the "|" is; "[…]" is selected */
function box(text) {
  const [from, to] = text.includes("[") ? [text.indexOf("["), text.indexOf("]") - 1] : [text.indexOf("|"), text.indexOf("|")];
  return {
    value: text.replace(/[|[\]]/g, ""),
    selectionStart: from,
    selectionEnd: to,
    heard: 0,
    setRangeText(letter, start, end) {
      this.value = this.value.slice(0, start) + letter + this.value.slice(end);
      this.selectionStart = this.selectionEnd = start + letter.length;
    },
    dispatchEvent(event) {
      if (event.type === "input") this.heard += 1;
    },
  };
}
const shown = (b) => `${b.value.slice(0, b.selectionStart)}|${b.value.slice(b.selectionStart)}`;

test("a button writes its letter at the cursor, or over what is selected", () => {
  const cases = [
    ["a|o", "ñ", "añ|o"],
    ["|", "á", "á|"],
    ["ni[n]o", "ñ", "niñ|o"],
    ["caf|", "é", "café|"],
  ];
  for (const [before, letter, after] of cases) {
    const b = box(before);
    write(b, letter);
    assert.equal(shown(b), after);
    // whoever listens to the box, as Svelte does, hears of it
    assert.equal(b.heard, 1);
  }
});

test("an apostrophe gives the letter before the cursor its mark", () => {
  const cases = [
    ["an|o", "añ|o"],
    ["a|rbol", "á|rbol"],
    ["AN|O", "AÑ|O"],
    // twice, for the "ü" of "pingüino"
    ["pingú|", "pingü|"],
  ];
  for (const [before, after] of cases) {
    const b = box(before);
    assert.equal(markBefore(b), true);
    assert.equal(shown(b), after);
    assert.equal(b.heard, 1);
  }
});

test("where there is nothing to mark it is an apostrophe", () => {
  for (const text of ["|", "|ano", "cas|", "año |", "ñ|", "[an]o"]) {
    const b = box(text);
    assert.equal(markBefore(b), false, text);
    assert.equal(b.heard, 0);
  }
});

test("every letter that has a button can be had from the keyboard as well", () => {
  const made = new Set(["n", "a", "e", "i", "o", "u", "ú"].map(marked));
  assert.deepEqual(made, new Set(LETTERS));
  assert.equal(marked("ñ"), null);
  assert.equal(marked("s"), null);
});
