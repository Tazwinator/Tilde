// What the player heard and typed in ("Mis palabras"). No `$lib` imports at
// runtime, so `node --test` can load this file as it is.
import type { OwnLookup, OwnState, OwnWord, Phrase } from "./contract";
import { grade } from "./grading.ts";

/** How much the box takes, as `own::MOST_CHARS` has it. */
export const MOST_CHARS = 120;

export const STATES: Record<OwnState, { label: string; en: string; style: string }> = {
  no_meaning: { label: "¿qué significa?", en: "meaning missing", style: "bg-mango-500/15 text-mango-500" },
  waiting: { label: "🌱 sale pronto", en: "coming up soon", style: "bg-grape-500/25 text-white" },
  learning: { label: "aprendiendo", en: "learning", style: "bg-tubo-500/15 text-tubo-500" },
  known: { label: "✓ conocida", en: "known", style: "bg-lime-500/20 text-lime-500" },
};

/** The Spanish of something on the list: the dictionary's word, or their text. */
export function spanishOf(own: OwnWord): string {
  return own.word?.lemma ?? own.es;
}

/** What they typed, where the list shows another word for it: "fuimos", of "ir". */
export function heardAs(own: OwnWord): string | null {
  if (!own.word) return null;
  const bare = own.es.replace(/^(el|la|los|las|un|una) /i, "");
  return grade(bare, own.word.lemma) === "right" ? null : own.es;
}

/** The text on the list that says this, however it was typed. */
export function textOnList(list: OwnWord[], text: string): OwnWord | null {
  return list.find((own) => !own.word && grade(own.es, text) !== "wrong") ?? null;
}

/** "Mis palabras" with this looked up, or, for more than its box takes, just
 * ready to type. */
export function toAdd(text: string): string {
  const typed = text.trim().replace(/\s+/g, " ");
  return `/words?add=${typed.length <= MOST_CHARS ? encodeURIComponent(typed) : ""}`;
}

/** What is waiting to come up in a session that anybody would start. What is
 * only for adults waits for theirs. */
export function waiting(list: OwnWord[]): number {
  return list.filter((own) => own.state === "waiting" && !own.adult).length;
}

/**
 * What the page asks about a text that can be kept as it was typed:
 * - "open": nothing else is just what they typed, so the form is there;
 * - "folded": the dictionary has it, and the form is a tap away, for one that
 *   means something else to them;
 * - null: there is nothing to keep, or it is a set phrase that has its own "+".
 */
export function ownForm(found: OwnLookup): "open" | "folded" | null {
  if (!/\p{L}/u.test(found.text) || samePhrase(found)) return null;
  return found.exact ? "folded" : "open";
}

/** The set phrase that was typed, if one was. */
export function samePhrase(found: OwnLookup): Phrase | null {
  return found.phrases.find((phrase) => grade(phrase.es, found.text) !== "wrong") ?? null;
}
