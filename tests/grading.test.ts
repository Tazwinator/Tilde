// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// Frontend unit tests: `npm test` (Node's built-in runner).
import { test } from "node:test";
import assert from "node:assert/strict";
import { grade, gradeForm, gradeWord, norm, otherForm, wroteWord } from "../src/lib/grading.ts";

test("an n typed for an ñ is a slip, and not the other way round", () => {
  assert.equal(grade("año", "año"), "right");
  assert.equal(grade("ano", "año"), "slip");
  assert.equal(grade("nino", "niño"), "slip");
  assert.equal(grade("el nino suena", "El niño sueña."), "slip");
  // the n of "nino" is an n, and the "ñ" had to be looked for
  assert.equal(grade("ñiño", "niño"), "wrong");
  assert.equal(grade("caña", "cana"), "wrong");
  // both at once
  assert.equal(grade("manana sera", "mañana será"), "slip");
  // no other letter will do, nor one too few or too many
  assert.equal(grade("amo", "año"), "wrong");
  assert.equal(grade("anno", "año"), "wrong");
  assert.equal(grade("anio", "año"), "wrong");
  assert.equal(grade("ao", "año"), "wrong");
});

test("missing accents are reported separately from wrong answers", () => {
  assert.equal(grade("hablo", "habló"), "slip");
  assert.equal(grade("este", "esté"), "slip");
  assert.equal(grade("pinguino", "pingüino"), "slip");
  assert.equal(grade("habló", "habló"), "right");
  assert.equal(grade("hablé", "habló"), "wrong");
});

test("case, spacing and punctuation don't matter", () => {
  assert.equal(grade("  ¿Dónde   ESTÁ el niño? ", "¿Dónde está el niño?"), "right");
  assert.equal(grade("dijo hola", "Dijo: «Hola»…"), "right");
  assert.equal(norm("¡Vale, “vale”!"), "vale vale");
  // a sentence of Tatoeba has a zero-width space before its full stop
  assert.equal(norm("ese paquete pesado\u200b."), "ese paquete pesado");
  assert.equal(norm("pa\u00adquete"), "paquete");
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
  // nor does a keyboard without an ñ
  assert.equal(wroteWord("tres anos", "años", "Tres años."), true);
  // not a word of the sentence as it stands: the whole sentence decides
  assert.equal(wroteWord("da me lo", "dame", "Dámelo."), null);
});

test("a word may come with an article, right or not", () => {
  assert.equal(gradeWord("perro", "perro"), "right");
  assert.equal(gradeWord("El perro", "perro"), "right");
  assert.equal(gradeWord("el mano", "mano"), "right");
  assert.equal(gradeWord("un arbol", "árbol"), "slip");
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
  assert.equal(gradeForm("comio", "comió", []), "slip");
  // a slip that makes no word at all is a slip, whatever else there is
  assert.equal(gradeForm("háblo", "habló", ["hablo"]), "slip");
  assert.equal(gradeForm("habló", "habló", ["hablo"]), "right");
  assert.equal(gradeForm("hable", "habló", ["hablo"]), "wrong");
});

test("an n for an ñ makes another form wrong too, if that is what it says", () => {
  // "enseno" can only be meant for "enseño": I teach, not they taught
  assert.equal(gradeForm("enseno", "enseñó", ["enseño"]), "wrong");
  assert.equal(gradeForm("enseno", "enseño", ["enseñó"]), "slip");
  assert.equal(gradeForm("ensenó", "enseñó", ["enseño"]), "slip");
});

test("a verb form may come with its person", () => {
  assert.equal(gradeForm("yo hablo", "hablo", ["habló"], "yo"), "right");
  assert.equal(gradeForm("ella habló", "habló", ["hablo"], "él/ella/usted"), "right");
  assert.equal(gradeForm("el habló", "habló", ["hablo"], "él/ella/usted"), "right");
  assert.equal(gradeForm("nosotras hablamos", "hablamos", [], "nosotros"), "right");
  // the slip is still one, and the other form still another
  assert.equal(gradeForm("nosotros hablabamos", "hablábamos", [], "nosotros"), "slip");
  assert.equal(gradeForm("yo habló", "hablo", ["habló"], "yo"), "wrong");
  // somebody else's, and a person with nothing after it
  assert.equal(gradeForm("tú hablo", "hablo", ["habló"], "yo"), "wrong");
  assert.equal(gradeForm("yo", "hablo", ["habló"], "yo"), "wrong");
});

test("the other form that an accent makes is named", () => {
  assert.equal(otherForm("hablo", "habló", ["hablo"]), "hablo");
  assert.equal(otherForm("yo habló", "hablo", ["habló"], "yo"), "habló");
  assert.equal(otherForm("enseno", "enseñó", ["enseño"]), "enseño");
  assert.equal(otherForm("háblo", "habló", ["hablo"]), null);
  assert.equal(otherForm("como", "habló", ["hablo"]), null);
});
