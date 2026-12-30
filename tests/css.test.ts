// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { PHONE } from "../src/lib/screen.ts";

const css = readFileSync(new URL("../src/app.css", import.meta.url), "utf8");

// A source check: there is no DOM here to focus anything in. Unlayered CSS
// beats every Tailwind utility, so a focus rule outside a layer overrides
// each element's own `outline-none` and `rounded-*`.
test("the focus ring sits in the base layer and leaves each element's shape alone", () => {
  assert.equal(css.split(":focus-visible {").length - 1, 1, "one :focus-visible rule");
  const layer = css.indexOf("@layer base {");
  assert.notEqual(layer, -1, "an @layer base block");
  // the block closes at the first "}" at the start of a line
  const base = css.slice(layer, css.indexOf("\n}", layer));
  const rule = base.indexOf(":focus-visible {");
  assert.notEqual(rule, -1, ":focus-visible is inside @layer base");
  const body = base.slice(rule, base.indexOf("}", rule));
  assert.match(body, /outline:/);
  assert.ok(!body.includes("border-radius"), "the ring must not reshape what it surrounds");
});

// Another source check. The session summary packs itself tighter by putting
// `data-tight` on its box when it doesn't fit: that only does anything while
// `short:` answers to the attribute as well as to a short window.
test("`short:` packs a short window, and a box that asks for it with data-tight", () => {
  const start = css.indexOf("@custom-variant short {");
  assert.notEqual(start, -1, "the short variant, in its block form");
  const variant = css.slice(start, css.indexOf("\n}", start));
  assert.match(variant, /@media \(height < 720px\) \{\s*@slot;/, "a window under 720 px high");
  assert.match(variant, /&:where\(\[data-tight\], \[data-tight\] \*\) \{\s*@slot;/, "the box marked data-tight and all inside it");
});

test("a box with more below fades out at its lower edge, in WebKit too", () => {
  const start = css.indexOf(".more-below {");
  assert.notEqual(start, -1, "the .more-below rule");
  const rule = css.slice(start, css.indexOf("}", start));
  const mask = /(?:^|\s)mask-image: (linear-gradient\(to bottom, #000 [^;]+, transparent\));/.exec(rule);
  assert.ok(mask, "a mask that is solid at the top and clear at the bottom");
  // older WebKitGTK only knows the prefixed property: both, with the same value
  assert.ok(rule.includes(`-webkit-mask-image: ${mask[1]};`), "the same mask under -webkit-");
});

/** The media query that one of the app's own variants stands for. */
function variantQuery(name) {
  const start = css.indexOf(`@custom-variant ${name} {`);
  assert.notEqual(start, -1, `the ${name} variant`);
  return /@media ([^{]+) \{/.exec(css.slice(start, css.indexOf("\n}", start)))[1];
}

test("a phone is the same thing to the styles, to their variables and to the scripts", () => {
  assert.equal(variantQuery("phone"), PHONE);
  assert.ok(css.includes(`@media ${PHONE} {\n  html {\n    --nav-w: 0px;`), "the side nav's width goes by the same query");
  // `side:` has to be its exact opposite, or a window could have two navs, or none
  const opposite = PHONE.replaceAll("<", ">=").replace(", ", " and ");
  assert.equal(variantQuery("side"), opposite);
});

test("no screen names a key to a phone, which has none", () => {
  const src = new URL("../src/", import.meta.url);
  const screens = readdirSync(src, { recursive: true }).filter((name) => name.endsWith(".svelte"));
  assert.ok(screens.length > 15);
  for (const name of screens) {
    const markup = readFileSync(new URL(name.replaceAll("\\", "/"), src), "utf8")
      .replace(/<script[\s\S]*?<\/script>/g, "")
      .replace(/<!--[\s\S]*?-->/g, "")
      // what a screen reader says instead of what is shown
      .replace(/aria-label="[^"]*"/g, "");
    for (const line of markup.split("\n")) {
      if (/\bEnter\b(?!")|\bEsc\b|Espacio|Retroceso|\btecla\b/.test(line)) assert.match(line, /key-hint/, `${name}: ${line.trim()}`);
    }
  }
});
