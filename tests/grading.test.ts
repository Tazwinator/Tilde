// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// Frontend unit tests: `npm test` (Node's built-in runner).
import { test } from "node:test";
import assert from "node:assert/strict";
import { grade, gradeForm, gradeWord, norm, wroteWord } from "../src/lib/grading.ts";

test("ñ is its own letter", () => {
  assert.equal(grade("ano", "año"), "wrong");
  assert.equal(grade("nino", "niño"), "wrong");
  assert.equal(grade("año", "año"), "right");
});

test("missing accents are reported separately from wrong answers", () => {
  assert.equal(grade("hablo", "habló"), "accents");
  assert.equal(grade("este", "esté"), "accents");
  assert.equal(grade("pinguino", "pingüino"), "accents");
  assert.equal(grade("habló", "habló"), "right");
  assert.equal(grade("hablé", "habló"), "wrong");
});

test("case, spacing and punctuation don't matter", () => {
  assert.equal(grade("  ¿Dónde   ESTÁ el niño? ", "¿Dónde está el niño?"), "right");
  assert.equal(grade("dijo hola", "Dijo: «Hola»…"), "right");
  assert.equal(norm("¡Vale, “vale”!"), "vale vale");
});

test("decomposed input matches precomposed answers", () => {
  assert.equal(grade("año", "año"), "right");
});

test("a dictation looks for the practised word, not the whole sentence", () => {
  const sentence = "Ella comió pan.";
  assert.equal(wroteWord("ella comió van", "comió", sentence), true);
  // by ear the accent doesn't tell
  assert.equal(wroteWord("Ella comio…", "comió", sentence), true);
  assert.equal(wroteWord("ella comía pan", "comió", sentence), false);
  assert.equal(wroteWord("ella comiópan", "comió", sentence), false);
  assert.equal(wroteWord("", "comió", sentence), false);
  // ñ is a letter, not an accent
  assert.equal(wroteWord("tres anos", "años", "Tres años."), false);
  // not a word of the sentence as it stands: the whole sentence decides
  assert.equal(wroteWord("da me lo", "dame", "Dámelo."), null);
});

test("a word may come with an article, right or not", () => {
  assert.equal(gradeWord("perro", "perro"), "right");
  assert.equal(gradeWord("El perro", "perro"), "right");
  assert.equal(gradeWord("el mano", "mano"), "right");
  assert.equal(gradeWord("un arbol", "árbol"), "accents");
  assert.equal(gradeWord("el gato", "perro"), "wrong");
  // the article alone is still a word like any other
  assert.equal(gradeWord("la", "la"), "right");
  assert.equal(gradeWord("el", "la"), "wrong");
  assert.equal(gradeWord("mi perro", "perro"), "wrong");
});

test("an accent makes a verb form wrong only if that is another form", () => {
  assert.equal(gradeForm("hablo", "habló", ["hablo"]), "wrong");
  assert.equal(gradeForm("HABLO ", "habló", ["hablo"]), "wrong");
  assert.equal(gradeForm("habló", "hablo", ["habló"]), "wrong");
  assert.equal(gradeForm("comio", "comió", []), "accents");
  // a slip that makes no word at all is a slip, whatever else there is
  assert.equal(gradeForm("háblo", "habló", ["hablo"]), "accents");
  assert.equal(gradeForm("habló", "habló", ["hablo"]), "right");
  assert.equal(gradeForm("hable", "habló", ["hablo"]), "wrong");
});
