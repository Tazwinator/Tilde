// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { STACKED, TOUCH } from "../src/lib/screen.ts";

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
  // in rem, as what has to fit is: with larger letters a window is short sooner
  assert.match(variant, /@media \(height < 45rem\) \{\s*@slot;/, "a window under 720 px high, with letters of the usual size");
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

/** What is true wherever a query in the form "(width < a), (height < b)" isn't. */
const opposite = (query) => query.replaceAll("<", ">=").replace(", ", " and ");

test("a phone is the same thing to the styles and to their variables", () => {
  const phone = variantQuery("phone");
  assert.ok(css.includes(`@media ${phone} {\n  html {\n    --nav-w: 0px;`), "the side nav's width goes by the same query");
  // `side:` has to be its exact opposite, or a window could have two navs, or none
  assert.equal(variantQuery("side"), opposite(phone));
});

test("a script that asks about the screen asks what the styles do", () => {
  assert.equal(variantQuery("touch"), TOUCH);
  assert.equal(variantQuery("stacked"), STACKED);
  // or a page could show neither a list nor the card in its place
  assert.equal(variantQuery("beside"), opposite(STACKED));
});

test("no button is smaller than a fingertip, unless it says how it makes up for it", () => {
  assert.match(css, /@media \(pointer: coarse\) \{\s*button \{\s*min-height: 2\.75rem;/);
  for (const [name, markup] of markups()) {
    for (const [, classes] of markup.matchAll(/<button\b[^>]*?class="([^"]*)"/g)) {
      if (!/\bmin-h-0\b/.test(classes)) continue;
      assert.match(classes, /\brelative\b/, `${name}: ${classes}`);
      assert.match(classes, /\bafter:-inset/, `${name}: ${classes}`);
    }
  }
});

/** every screen and part of one, by its name, without its script and its comments */
function markups() {
  const src = new URL("../src/", import.meta.url);
  return readdirSync(src, { recursive: true })
    .filter((name) => name.endsWith(".svelte"))
    .map((name) => [
      name,
      readFileSync(new URL(name.replaceAll("\\", "/"), src), "utf8")
        .replace(/<script[\s\S]*?<\/script>/g, "")
        .replace(/<!--[\s\S]*?-->/g, ""),
    ]);
}

test("every page has a name of its own, for the tab, the history and a screen reader", () => {
  const routes = new URL("../src/routes/", import.meta.url);
  const pages = readdirSync(routes, { recursive: true }).filter((name) => name.endsWith("+page.svelte"));
  assert.ok(pages.length > 12);
  const names = new Map(markups());
  for (const page of pages) {
    const dir = `routes/${page.replaceAll("\\", "/")}`.replace(/\+page\.svelte$/, "");
    // the page itself, or what it is made of
    const has = [...names].some(([name, markup]) => {
      const file = name.replaceAll("\\", "/");
      return file.startsWith(dir) && !file.slice(dir.length).includes("/") && markup.includes("<PageTitle is=");
    });
    assert.ok(has, `${page} has no <PageTitle>`);
  }
});

// A phone may have its keyboard up, and a tablet has one on the screen too:
// what goes by the width alone forgets the tablet.
test("the phone's packing of a target comes with the same for fingers on a larger screen", () => {
  for (const [name, markup] of markups()) {
    for (const [classes] of markup.matchAll(/class="[^"]*"/g)) {
      if (/\bphone:h-11\b/.test(classes)) assert.match(classes, /\btouch:h-11\b/, `${name}: ${classes}`);
    }
  }
});

test("no screen names a key to a phone, which has none", () => {
  const screens = markups();
  assert.ok(screens.length > 15);
  for (const [name, markup] of screens) {
    // what a screen reader says instead of what is shown
    for (const line of markup.replace(/aria-label="[^"]*"/g, "").split("\n")) {
      if (/\bEnter\b(?!")|\bEsc\b|Espacio|Retroceso|\btecla\b/.test(line)) assert.match(line, /key-hint/, `${name}: ${line.trim()}`);
    }
  }
});
