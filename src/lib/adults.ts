// What is only for adults: the words, sentences and set phrases that come up
// in one kind of session, and in no other.
import type { AdultNote, Bilingual } from "./contract";

/** The name of those sessions. "Taco" is a swear word in Spain, and lunch. */
export const ADULTS: Bilingual = { es: "Tacos y palabrotas", en: "Swear words («tacos», in Spain)" };

/** Where to look for something that is only for adults. */
export const ONLY_THERE: Bilingual = { es: `Solo sale en «${ADULTS.es}».`, en: "It only comes up in the swear words session." };

const STRENGTHS: readonly Bilingual[] = [
  { es: "No es una palabrota", en: "Not a swear word" },
  { es: "🌶️ Suave", en: "Mild" },
  { es: "🌶️🌶️ Fuerte", en: "Strong" },
  { es: "🌶️🌶️🌶️ Muy fuerte", en: "Very strong" },
];

/** How strong a word is, in one line; for a slur, who it is against. */
export function strengthOf(note: AdultNote): Bilingual {
  if (note.against) return { es: `⚠️ Insulto contra ${note.against.es}`, en: `A slur against ${note.against.en}` };
  return STRENGTHS[note.strength ?? 0];
}
