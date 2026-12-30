// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// Why it is "la mano": what a miss on an article says.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { articleReason } from "../src/lib/articles.ts";

const reason = (article, noun, gender, ending = null, exception = false) => articleReason({ noun, article, gender, ending, exception });

test("a noun that ends as its gender does gets the rule", () => {
  assert.equal(reason("la", "canción", "f", "ción").es, "Casi todas las palabras en «‑ción» son femeninas.");
  assert.equal(reason("el", "viaje", "m", "aje").es, "Casi todas las palabras en «‑aje» son masculinas.");
  assert.equal(reason("el", "viaje", "m", "aje").en, "Nearly all words ending in «‑aje» are masculine.");
});

test("one that doesn't gets the rule and others like it, never itself", () => {
  assert.equal(
    reason("la", "mano", "f", "o", true).es,
    "Casi todas las palabras en «‑o» son masculinas, pero esta no. Es como «la foto» o «la moto».",
  );
  assert.equal(reason("el", "día", "m", "a", true).es, "Casi todas las palabras en «‑a» son femeninas, pero esta no. Es como «el mapa» o «el planeta».");
  assert.equal(reason("el", "camión", "m", "ión", true).en, "Nearly all words ending in «‑ión» are feminine, but not this one. It's like «el avión».");
  assert.equal(reason("el", "problema", "m", "a", true).es, "Muchas palabras en «‑ma» son masculinas, como «el tema» o «el sistema».");
  // "la forma" is no exception to anything
  assert.equal(reason("la", "forma", "f", "a").es, "Casi todas las palabras en «‑a» son femeninas.");
});

test("one whose ending says nothing says so, with its article", () => {
  assert.equal(reason("la", "noche", "f").es, "Su final no dice nada. Apréndela con su artículo: «la noche».");
});

test("a feminine noun with «el» is explained before its ending", () => {
  assert.match(reason("el", "agua", "f", "a").es, /^Es femenina, pero lleva «el»/);
  assert.match(reason("el", "hambre", "f").en, /^It's feminine, but it takes «el»/);
});

test("every ending the backend knows has its rule here, and the same gender", () => {
  const rust = readFileSync(new URL("../crates/tilde-app/src/session/articles.rs", import.meta.url), "utf8");
  const table = rust.slice(rust.indexOf("const ENDINGS"), rust.indexOf("];\n", rust.indexOf("const ENDINGS")));
  const endings = [...table.matchAll(/\("(\S+)", "([mf])"/g)];
  assert.equal(endings.length, 11);
  for (const [, ending, gender] of endings) {
    const { es, en } = reason(gender === "f" ? "la" : "el", "palabra", gender, ending);
    assert.equal(es, `Casi todas las palabras en «‑${ending}» son ${gender === "f" ? "femeninas" : "masculinas"}.`);
    assert.ok(en.endsWith(gender === "f" ? "feminine." : "masculine."), ending);
  }
});
