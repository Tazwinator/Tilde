// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// The screens are in Spanish, and every text on them has its English one tap
// away: under it, in an `<En>`, an `<English>` or an element with lang="en".
// These tests read the source of every screen and say which text has none, so
// that a new one can't ship without it. How to write a text that passes:
// "Interface text" in docs/ARCHITECTURE.md.
import { test } from "node:test";
import assert from "node:assert/strict";
import { globSync, readFileSync } from "node:fs";
import { parse } from "svelte/compiler";
import { ERRORS, errorInEnglish } from "../src/lib/errors.ts";

/** Words that are the same in both languages, and names. */
const SAME = new Set("Tilde XP EN ES Tatoeba Wiktionary Piper CC BY SA min kB MB Bravo".split(" "));

/**
 * Texts that may stand without English, by file, each with its reason. Think
 * twice before adding one: the player came here because they don't know
 * Spanish yet.
 */
const ALLOWED: Record<string, string[]> = {
  // the name of the language, under the menu; and a badge just won, which is
  // gone in four seconds and stands in Estadísticas with its English
  "src/routes/+layout.svelte": ["español · es-ES", "{t.badge.name.es}", "{t.badge.description.es}"],
  // the front of the card: its English is the answer
  "src/lib/components/rounds/ReviewCard.svelte": ["{round.es}"],
  // from the player's own subtitles, which come without English
  "src/routes/sentences/+page.svelte": ["{s.es}"],
  // the level's name, on the next line, has the English of both
  "src/routes/stories/StorySummary.svelte": ["🎉 ¡Nivel"],
  // the same; and what is gone before it could be tapped: loading, and the flash after an answer
  "src/routes/play/PlaySession.svelte": ["🎉 ¡Nivel", "Preparando la mesa…", "¡NIVEL {}! {}", "¡Muy bien!"],
  "src/routes/sidecar/+page.svelte": ["cargando…"],
  // the last is the title of the system's own window
  "src/routes/settings/+page.svelte": ["Cargando ajustes…", "¡Copiado! ✓", "¡Guardado! ✓", "Carpeta para las copias de Tilde"],
  // for screen readers and the mouse; the legend above says them in both
  "src/routes/progress/+page.svelte": ["se te ha quedado", "ya la conocías", "acertada un día", "todavía no"],
  // parts of texts that have their English where they are shown
  "src/lib/tenses.ts": ["el {}"],
  "src/routes/explore/+page.svelte": ["él/ella/usted"],
  // to copy and paste somewhere else
  "src/lib/disputed.ts": ["Mi respuesta: {}"],
  // nouns with their article, to choose an example from
  "src/lib/articles.ts": ["el día", "el mapa", "el planeta", "la mano", "la foto", "la moto", "el avión", "el camión", "la flor", "la labor", "el problema", "el tema", "el sistema", "el programa"],
};

/** Files, or beginnings of messages, in the Rust code that no screen of the app shows. */
const NOT_ON_A_SCREEN = [
  // the system's own windows, before Tilde's
  "src-tauri/src/lib.rs",
  // to the phone, always in both languages
  "crates/tilde-server/src/ntfy.rs",
];

// ---------- reading the source ----------

const sources = new Map(
  globSync("src/**/*.{svelte,ts}")
    .map((file) => file.replaceAll("\\", "/"))
    .sort()
    .map((file) => [file, readFileSync(file, "utf8")]),
);
const screens = new Map([...sources].filter(([file]) => file.endsWith(".svelte")).map(([file, source]) => [file, parse(source, { modern: true })]));

/** collects the texts that nothing excuses, as «file:line text» */
function complaints() {
  const found: string[] = [];
  const used = new Set<string>();
  return {
    found,
    say(file: string, at: number, text: string) {
      const said = text.replace(/\s+/g, " ").trim();
      if (ALLOWED[file]?.includes(said)) used.add(`${file} ${said}`);
      else found.push(`${file}:${sources.get(file).slice(0, at).split("\n").length} ${said}`);
    },
    used,
  };
}

const BLOCKS = ["fragment", "consequent", "alternate", "body", "fallback", "pending", "then", "catch"];

/** the markup right inside a node */
const inside = (node) => BLOCKS.flatMap((key) => (node[key]?.type === "Fragment" ? node[key].nodes : []));
const some = (node, test): boolean => test(node) || inside(node).some((n) => some(n, test));
const all = (node, test): any[] => [...(test(node) ? [node] : []), ...inside(node).flatMap((n) => all(n, test))];

const attribute = (node, name) => node.attributes?.find((a) => a.type === "Attribute" && a.name === name);

function literal(attr): string | null {
  if (attr?.type !== "Attribute" || attr.value === true) return null;
  const value = [attr.value].flat();
  return value.every((v) => v.type === "Text") ? value.map((v) => v.data).join("") : null;
}

const templateText = (node) => node.quasis.map((q) => q.value.cooked).join("{}");

// ---------- the markup ----------

/** the English of what it stands with: also `{sentence.en}`, which is always there to read */
const isEnglish = (node) =>
  (node.type === "Component" && node.name === "En") ||
  (node.type === "ExpressionTag" && node.expression.type === "MemberExpression" && /^en$|En$/.test(node.expression.property.name)) ||
  literal(attribute(node, "lang")) === "en";

/** draws a text in both languages: it needs no English, and is none for another */
const isBoth = (node) => node.type === "Component" && node.name === "English";

/** what it holds is for screen readers */
const isUnseen = (node) => /\bsr-only\b/.test(literal(attribute(node, "class")) ?? "");

/** the texts a piece of code may put on the screen: «a» and «b» of `x ? "a" : "b"`, not the "c" of `x === "c"` */
function texts(node, source: string): { text: string; at: number }[] {
  const those = (...nodes) => nodes.flatMap((n) => texts(n, source));
  switch (node.type) {
    case "Literal":
      return typeof node.value === "string" ? [{ text: node.value, at: node.start }] : [];
    case "TemplateLiteral":
      return [{ text: templateText(node), at: node.start }, ...those(...node.expressions)];
    case "ConditionalExpression":
      // `english.shown ? "Type…" : "Escribe…"`, where there is no room for both
      if (node.test.type === "MemberExpression" && node.test.property.name === "shown") return [];
      return those(node.consequent, node.alternate);
    case "LogicalExpression":
      return those(node.left, node.right);
    case "BinaryExpression":
      return node.operator === "+" ? those(node.left, node.right) : [];
    case "CallExpression":
      return node.callee.name === "plural" ? those(...node.arguments) : [];
    case "MemberExpression":
      // the Spanish half of a text in both languages
      return node.property.name === "es" ? [{ text: `{${source.slice(node.start, node.end)}}`, at: node.start }] : [];
    default:
      return [];
  }
}

const needsEnglish = (text: string) => (text.match(/\p{L}{2,}/gu) ?? []).some((word) => !SAME.has(word));

/** in the middle of a line: its English may stand at the end of that */
const INLINE = new Set(["span", "strong", "b", "em", "i", "a", "small", "sup"]);

const isElement = (node) => node.type === "Component" || node.type === "RegularElement";
const isInline = (node) => node.type === "RegularElement" && INLINE.has(node.name);

/** English in the line itself: what a paragraph or a button beside it holds is that one's */
const inLine = (node): boolean => isEnglish(node) || ((!isElement(node) || isInline(node)) && inside(node).some(inLine));

/**
 * Whether there is English beside a text. `around` says where the text is,
 * outermost first: at each step an element or a block, and all that stands in
 * the same branch of its parent.
 */
function hasEnglish(around: { node; nodes: any[] }[]): boolean {
  for (let i = around.length - 1; i >= 0; i--) {
    const { node, nodes } = around[i];
    if (nodes.some((n) => n !== node && inLine(n))) return true;
    const parent = around[i - 1]?.node;
    if (!parent) return false;
    if (!isElement(parent) || isInline(parent)) continue;
    // or right after the element. An `En` further in is another text's.
    const next = around[i - 1].nodes.slice(around[i - 1].nodes.indexOf(parent) + 1).find((n) => n.type !== "Text" || n.data.trim());
    if (next) return isEnglish(next) || some(next, (n) => isEnglish(n) && n.name !== "En");
    // the last thing in its paragraph: after that, then
    if (around[i - 2]?.node.name !== "p") return false;
    i--;
  }
  return false;
}

/** the same as `inside`, a branch at a time */
const branches = (node): any[][] => BLOCKS.flatMap((key) => (node[key]?.type === "Fragment" ? [node[key].nodes] : []));

test("every Spanish text on a screen has its English beside it", () => {
  const { found, say } = complaints();
  for (const [file, root] of screens) {
    if (file === "src/lib/components/English.svelte") continue;
    const source = sources.get(file);
    const walk = (node, around: any[]) => {
      if (isEnglish(node) || isBoth(node) || isUnseen(node)) return;
      const said = node.type === "Text" ? [{ text: node.data, at: node.start }] : node.type === "ExpressionTag" ? texts(node.expression, source) : [];
      for (const { text, at } of said) if (needsEnglish(text) && !hasEnglish(around)) say(file, at, text);
      // the name of the tab: the page says it again, with its English
      if (node.type === "Component" && node.name === "PageTitle") return;
      // a hint in a box, or a text handed to a component, in one language only
      for (const attr of node.type === "Component" ? node.attributes : [attribute(node, "placeholder")]) {
        const text = literal(attr);
        // `ariaLabel` is an `aria-label` further in: for screen readers
        if (text && attr.name !== "class" && attr.name !== "ariaLabel" && needsEnglish(text)) say(file, attr.start, text);
      }
      for (const nodes of branches(node)) for (const child of nodes) walk(child, [...around, { node: child, nodes }]);
    };
    walk({ type: "Root", fragment: root.fragment }, []);
  }
  assert.deepEqual(found, [], `without English:\n${found.join("\n")}\n`);
});

// ---------- the scripts ----------

const SPANISH =
  /[áéíóúñ¿¡]|(^|[\s«])(el|la|los|las|de|que|un|una|en|y|tu|tus|para|con|por|se|es|sin|más|te|lo|al|del|esa|ese|esta|este|ya|son|caben|mi)(?=[\s».,:;]|$)/iu;
const isSpanishPhrase = (text: string) => (text.match(/\p{L}{2,}|\{\}/gu) ?? []).length > 1 && SPANISH.test(text);

test("every Spanish text in the code stands next to its English", () => {
  const { found, say } = complaints();
  for (const [file, source] of sources) {
    if (file === "src/lib/errors.ts") continue;
    const scripts = file.endsWith(".ts")
      ? [{ ...parse(`<script lang="ts">${source}</script>`, { modern: true }).instance, from: '<script lang="ts">'.length }]
      : [screens.get(file).instance, screens.get(file).module];
    for (const script of scripts.filter(Boolean)) {
      const walk = (node) => {
        if (Array.isArray(node)) return node.forEach(walk);
        if (typeof node?.type !== "string") return;
        if (node.type === "ObjectExpression") {
          // { es: "…", en: "…" }, or { label: "…", en: "…" }
          const both = node.properties.some((p) => p.key?.name === "en");
          for (const p of node.properties) if (!both || p.value?.type === "ObjectExpression") walk(p.value ?? p.argument);
          return;
        }
        // text.es += "…", with its text.en
        if (node.type === "AssignmentExpression" && node.left.property?.name === "es") return;
        if (node.type === "ConditionalExpression" && node.test.property?.name === "shown") return;
        if (node.type === "ImportDeclaration" || node.type === "TSInterfaceDeclaration" || node.type === "TSTypeAliasDeclaration") return;
        const text = node.type === "Literal" ? node.value : node.type === "TemplateLiteral" ? templateText(node) : null;
        // an error has its English in errors.ts
        if (typeof text === "string" && isSpanishPhrase(text) && !(text in ERRORS)) say(file, node.start - (script.from ?? 0), text);
        for (const key in node) if (key !== "type" && key !== "loc" && !key.endsWith("Comments")) walk(node[key]);
      };
      walk(script.content);
    }
  }
  assert.deepEqual(found, [], `without English:\n${found.join("\n")}\n`);
});

// ---------- the way to it ----------

/** they bring a button of their own */
const PARTS = new Set(["EnglishPart", "Section", "Modal"]);
const calls = (node) => {
  const call = node.type === "RenderTag" ? node.expression : null;
  return (call?.type === "ChainExpression" ? call.expression : call)?.callee?.name;
};
const setsItself = (node) => node.attributes.some((a) => a.name === "shown");

test("whoever shows English has an «EN» to ask for it", () => {
  const found: string[] = [];
  const makesOne = (file: string) => /\bownEnglish\(\)/.test(sources.get(file));
  const name = (file: string) => file.split("/").pop();

  // the screens that draw a component, or draw one that does
  const drawnBy = (file: string, seen = new Set<string>()): string[] => {
    for (const [other, source] of sources) {
      if (!seen.has(other) && new RegExp(`import \\w+ from "[^"]*/${name(file).replace(".", "\\.")}"`).test(source)) {
        seen.add(other);
        drawnBy(other, seen);
      }
    }
    return [...seen];
  };

  for (const [file, root] of screens) {
    if (["En.svelte", "English.svelte", "EnglishButton.svelte", "EnglishPart.svelte"].includes(name(file))) continue;
    const top = { type: "Root", fragment: root.fragment };
    const snippets = new Map(all(top, (n) => n.type === "SnippetBlock").map((n) => [n.expression.name, n]));
    /** what a part holds, without the parts inside it; the snippets it draws belong to it */
    const reach = (node, test, seen = new Set()): boolean =>
      inside(node).some((n) => {
        if (n.type === "SnippetBlock" && node !== n && !["children", "control"].includes(n.expression.name)) return false;
        if (test(n)) return true;
        if (n.type === "Component" && PARTS.has(n.name)) return false;
        const snippet = snippets.get(calls(n));
        if (snippet && !seen.has(snippet)) return seen.add(snippet), reach(snippet, test, seen);
        return reach(n, test, seen);
      });
    const isText = (n) => n.type === "Component" && (n.name === "En" || isBoth(n)) && !setsItself(n);
    const isButton = (n) => n.type === "Component" && n.name === "EnglishButton" && !setsItself(n);
    /** a component that brings the button of the part it is drawn in, like Home's first card */
    const bringsOne = (n) => {
      if (n.type !== "Component") return false;
      const other = [...screens.keys()].find((f) => name(f) === `${n.name}.svelte`);
      return other !== undefined && !makesOne(other) && some({ type: "Root", fragment: screens.get(other).fragment }, isButton);
    };
    const canAsk = (node) => reach(node, (n) => isButton(n) || bringsOne(n));

    for (const part of all(top, (n) => n.type === "Component" && n.name === "EnglishPart")) {
      if (!canAsk(part)) found.push(`${file}:${sources.get(file).slice(0, part.start).split("\n").length} an EnglishPart without an EnglishButton`);
    }
    if (makesOne(file)) {
      if (!canAsk(top)) found.push(`${file} makes a part of its own, and has no EnglishButton in it`);
    } else if (reach(top, isText) && !drawnBy(file).some((f) => makesOne(f) || /<(EnglishPart|Section|Modal)\b/.test(sources.get(f)))) {
      found.push(`${file} has English that nothing can show: call ownEnglish() and add an EnglishButton`);
    }
  }
  assert.deepEqual(found, [], `no way to the English:\n${found.join("\n")}\n`);
});

// ---------- errors ----------

test("every error has its English", () => {
  const found: string[] = [];
  const strings = new Set<string>();
  for (const file of globSync("{crates/tilde-app/src,crates/tilde-server/src,src-tauri/src}/**/*.rs").sort()) {
    const path = file.replaceAll("\\", "/");
    if (/\/tests(\.rs|\/)/.test(path) || NOT_ON_A_SCREEN.includes(path)) continue;
    const code = readFileSync(file, "utf8")
      .replace(/#\[cfg\(test\)\]\s*mod \w+ \{[^]*$/, "")
      .replace(/^\s*\/\/.*$/gm, "");
    for (const [, inQuotes] of code.matchAll(/"((?:[^"\\]|\\[^])*)"/g)) {
      const text = inQuotes.replace(/\\\r?\n\s*/g, "").replace(/\{[^}]*\}/g, "{}");
      strings.add(text);
      // a sentence, from a capital to its end; the rest is SQL, keys and tests
      const isMessage = /^\p{Lu}\p{Ll}[^]*([.?!]|\{\})$/u.test(text) && isSpanishPhrase(text);
      if (isMessage && !(text in ERRORS) && !NOT_ON_A_SCREEN.some((start) => text.startsWith(start))) found.push(`${path} ${text}`);
    }
  }
  // the ones that the frontend words itself
  for (const source of sources.values()) for (const [, a, b] of source.matchAll(/"([^"\n]*)"|`([^`]*)`/g)) strings.add((a ?? b).replace(/\$\{[^}]*\}/g, "{}"));

  assert.deepEqual(found, [], `not in src/lib/errors.ts:\n${found.join("\n")}\n`);
  assert.deepEqual(Object.keys(ERRORS).filter((error) => !strings.has(error)), [], "in src/lib/errors.ts, and nothing says it any more");
});

test("an error on screen finds its English, with what it is about", () => {
  assert.equal(errorInEnglish("No existe esa copia."), "There is no such backup.");
  assert.equal(errorInEnglish("No se pudo leer la copia: disco (5)\nlleno"), "The backup could not be read: disco (5)\nlleno");
  assert.equal(errorInEnglish("Son muchas frases: caben 40."), "That's too many sentences: there is room for 40.");
  assert.equal(errorInEnglish("algo que no conocemos"), null);
});

test("nothing is excused that isn't there any more", () => {
  for (const [file, excused] of Object.entries(ALLOWED)) {
    const source = sources.get(file).replace(/\s+/g, " ").replace(/\$\{[^}]*\}/g, "{}");
    for (const text of excused) assert.ok(source.includes(text), `${file} no longer has «${text}»`);
  }
});
