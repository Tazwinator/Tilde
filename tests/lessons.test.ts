// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// What the screens say about the grammar lessons.
import { test } from "node:test";
import assert from "node:assert/strict";
import { lessonResult, lessonState, lessonToPropose, lessonWaitingFor, nextLesson, pieces } from "../src/lib/lessons.ts";

/** Lessons a, b, c…: each `[finished, readable]` of ten questions. */
const list = (...lessons) =>
  lessons.map(([finished, readable], i) => {
    const id = "abc"[i];
    return { id, title: { es: `La ${id}`, en: `The ${id}` }, finished, questions: 10, readable, opens: null };
  });

test("the first lesson that isn't finished is the next one", () => {
  const some = list([true, 10], [false, 3], [false, 0]);
  assert.deepEqual(some.map((l) => lessonState(some, l)), ["done", "next", "later"]);
  assert.equal(nextLesson(list([true, 10])), null);
  assert.equal(nextLesson([]), null);
});

test("Home proposes the next lesson once all of it can be read, and no other", () => {
  assert.equal(lessonToPropose(list([false, 9])), null);
  assert.equal(lessonToPropose(list([false, 10])).id, "a");
  assert.equal(lessonToPropose(list([true, 10], [false, 9], [false, 10])), null);
  assert.equal(lessonToPropose(list([true, 10])), null);
});

test("a lesson that isn't finished says what it is waiting for", () => {
  const waiting = (l, i) => lessonWaitingFor(l, l[i]);
  assert.match(waiting(list([false, 4]), 0).es, /Ahora puedes leer 4 de las 10 preguntas\.$/);
  assert.match(waiting(list([false, 4]), 0).en, /You can read 4 of the 10 questions now\.$/);
  assert.equal(waiting(list([false, 10]), 0).es, "Ya conoces todas sus palabras. ¡Es buen momento!");
  assert.equal(waiting(list([false, 10], [false, 10]), 1).es, "Ya conoces sus palabras. Antes viene «La a».");
});

test("the summary says when it comes back, and never scolds", () => {
  const well = lessonResult(8, 10, null);
  assert.equal(well.readAgain, false);
  assert.match(well.text.es, /vuelve en tus sesiones/);
  const badly = lessonResult(5, 10, null);
  assert.equal(badly.readAgain, true);
  assert.match(badly.text.es, /^5 de 10\./);
  assert.match(badly.text.en, /^5 out of 10\./);
  assert.equal(lessonResult(6, 10, null).readAgain, false);
  // every miss was taken back: there is nothing to have done badly
  assert.equal(lessonResult(0, 0, null).readAgain, false);
});

test("the summary names the tense that a lesson opened", () => {
  const opened = lessonResult(8, 10, { es: "Pretérito perfecto", en: "Present perfect" });
  assert.match(opened.text.es, /un tiempo nuevo: pretérito perfecto\.$/);
  assert.match(opened.text.en, /a new tense open: present perfect\.$/);
});

test("what is between asterisks stands out", () => {
  assert.deepEqual(pieces("Con *ser* y *estar*."), [
    { text: "Con ", strong: false },
    { text: "ser", strong: true },
    { text: " y ", strong: false },
    { text: "estar", strong: true },
    { text: ".", strong: false },
  ]);
  assert.deepEqual(pieces("*Es* así"), [
    { text: "Es", strong: true },
    { text: " así", strong: false },
  ]);
  assert.deepEqual(pieces("Nada."), [{ text: "Nada.", strong: false }]);
});
