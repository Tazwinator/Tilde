/**
 * What Tilde says about a sentence it has listened to. The recogniser gets
 * words wrong too, and more so with somebody who is learning: what it didn't
 * understand is never called a mistake, and when that is most of the
 * sentence, Tilde takes it for its own. No runtime imports, so `node --test`
 * can load it.
 */
import type { Bilingual, SaidWord } from "./contract";

/** The words of a sentence said aloud, or why there are none to show. */
export type Listened = readonly SaidWord[] | "listening" | "failed";

/** `few`: too little to be worth showing word by word. */
export type Caught = "all" | "most" | "few";

export function caught(words: readonly SaidWord[]): Caught {
  const understood = words.filter((w) => w.understood).length;
  if (understood === words.length) return "all";
  return understood * 2 >= words.length ? "most" : "few";
}

export const CAUGHT: Record<Caught, Bilingual> = {
  all: { es: "¡Te he entendido todo! 🎉", en: "I understood all of it!" },
  most: {
    es: "He entendido lo verde. Lo demás puede ser culpa mía: tócalo y te lo digo.",
    en: "I understood what's in green. The rest may be my fault: tap it and I'll say it.",
  },
  few: {
    es: "No te he oído bien, y puede ser culpa mía. ¿Otra vez, un poco más despacio?",
    en: "I didn't hear you well, and it may be my fault. Once more, a little slower?",
  },
};

export const LISTENING: Bilingual = { es: "Estoy escuchando lo que has dicho…", en: "I'm listening to what you said…" };

export const NOT_HEARD: Bilingual = {
  es: "Esta vez no he podido escucharte. El fallo es mío, no tuyo.",
  en: "I couldn't listen to you this time. That's my mistake, not yours.",
};

/** What to say about a word that wasn't understood, once the player asks. */
export function inItsPlace(word: SaidWord): Bilingual {
  return word.instead === null
    ? { es: `«${bare(word.text)}» no lo he oído con claridad.`, en: `I didn't hear “${bare(word.text)}” clearly.` }
    : { es: `En vez de «${bare(word.text)}» he oído «${word.instead}».`, en: `Instead of “${bare(word.text)}” I heard “${word.instead}”.` };
}

/** A word without the punctuation around it, to be spoken or quoted. */
export function bare(text: string): string {
  return text.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "");
}
