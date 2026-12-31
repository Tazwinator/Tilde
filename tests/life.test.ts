// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import {
  dayOf,
  emptyLine,
  HELPS,
  hint,
  HOWS,
  lessHelp,
  missionNow,
  missionsByLevel,
  pastedLines,
  pieceMarks,
  PLACES,
  shownWith,
  togglePlace,
  withPasted,
} from "../src/lib/life.ts";

const rust = readFileSync(new URL("../crates/tilde-app/src/life/missions.rs", import.meta.url), "utf8");
const list = (name) => [...new RegExp(`pub const ${name}: [^=]+= \\[([^\\]]*)\\]`).exec(rust)[1].matchAll(/"([^"]+)"/g)].map((m) => m[1]);

test("the screens know the places and the answers that the commands do", () => {
  assert.deepEqual(PLACES.map((p) => p.id), list("PLACES"));
  assert.deepEqual(HOWS.map((h) => h.id), list("HOW"));
});

test("a hint keeps the first letters and what is around the words", () => {
  assert.equal(hint("¡Qué rico!"), "¡Q__ r___!");
  assert.equal(hint("Mi palabra favorita es «ñandú»."), "M_ p______ f_______ e_ «ñ____».");
  assert.equal(hint("¿Y tú? A las 8."), "¿Y t_? A l__ 8.");
  // an accent written as a character of its own is no letter of its own
  assert.equal(hint("más"), "m__");
});

test("with less help there is less to see, and no less than none", () => {
  assert.deepEqual(HELPS.map((h) => shownWith(h.id, "Hola")), ["Hola", "H___", "· · ·"]);
  assert.deepEqual([0, 1, 2].map(lessHelp), [1, 2, null]);
});

test("a tap on a place takes it away, and another brings it back", () => {
  assert.deepEqual(togglePlace([], "casa"), ["casa"]);
  assert.deepEqual(togglePlace(["mesa", "casa"], "mesa"), ["casa"]);
});

test("the mission to show, and the list of all of them by level", () => {
  const missions = [{ id: "a", level: 100 }, { id: "b", level: 0 }, { id: "c", level: 100 }];
  assert.equal(missionNow({ missions, now: "c" }).id, "c");
  assert.equal(missionNow({ missions, now: null }), null);
  assert.deepEqual(missionsByLevel(missions).map((g) => [g.level, g.missions.map((m) => m.id)]), [[0, ["b"]], [100, ["a", "c"]]]);
});

test("the diary says when in words", () => {
  const now = new Date(2027, 0, 2, 9, 30);
  const at = (...date) => new Date(...date).getTime() / 1000;
  assert.equal(dayOf(at(2027, 0, 2, 0, 5), now).es, "hoy");
  assert.equal(dayOf(at(2027, 0, 1, 23, 55), now).es, "ayer");
  assert.equal(dayOf(at(2026, 11, 31, 12), now).es, "31 de diciembre de 2026");
  assert.equal(dayOf(at(2027, 0, 1, 12), new Date(2027, 4, 1)).es, "1 de enero");
  // a clock put back is still today
  assert.equal(dayOf(at(2027, 0, 2, 9, 31), now).es, "hoy");
});

test("a piece says what was done with it, and nothing of what wasn't", () => {
  const piece = { rehearsals: 0, leastHelp: null, performedAt: null };
  assert.deepEqual(pieceMarks(piece), []);
  assert.deepEqual(pieceMarks({ ...piece, rehearsals: 1, leastHelp: 0 }).map((m) => m.text.es), ["Practicado 1 vez"]);
  assert.deepEqual(pieceMarks({ ...piece, rehearsals: 3, leastHelp: 1 }).map((m) => m.text.en), ["Practised 3 times"]);
  assert.deepEqual(pieceMarks({ ...piece, rehearsals: 3, leastHelp: 2, performedAt: 5 }).map((m) => m.emoji), ["🎤", "🧠"]);
});

test("a pasted text is cut into its sentences", () => {
  assert.deepEqual(pastedLines("Hola a todos. Me llamo Eva.\n\n¿Qué tal? ¡Salud!\r\n"), ["Hola a todos.", "Me llamo Eva.", "¿Qué tal?", "¡Salud!"]);
  // not after a dot in the middle of one
  assert.deepEqual(pastedLines("Son las 8.30 y espero… y espero."), ["Son las 8.30 y espero… y espero."]);
  assert.deepEqual(pastedLines("Dijo «hola.» Y nada más."), ["Dijo «hola.»", "Y nada más."]);
});

test("pasting several sentences makes a line of each", () => {
  const line = (es) => ({ say: { es, en: "" }, act: null });
  assert.deepEqual(withPasted([emptyLine()], 0, "Uno. Dos."), [line("Uno."), line("Dos.")]);
  assert.deepEqual(withPasted([line("a"), line("b")], 0, "Uno.\nDos."), [line("a"), line("Uno."), line("Dos."), line("b")]);
});
