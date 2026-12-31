import type { Bilingual, WordCard, WordHit } from "./contract";

interface Glossy {
  glossEn: string | null;
  glossEs: string | null;
}

/** Pick gloss text per definition_lang setting ("es" → glossEs with EN fallback, else EN first). */
export function glossText(w: Glossy, definitionLang: string): string {
  if (definitionLang === "es") {
    return w.glossEs ?? w.glossEn ?? "";
  }
  return w.glossEn ?? w.glossEs ?? "";
}

export type Glossable = WordCard | WordHit;

const POS_LABELS: Record<string, Bilingual> = {
  noun: { es: "sustantivo", en: "noun" },
  verb: { es: "verbo", en: "verb" },
  adj: { es: "adjetivo", en: "adjective" },
  adv: { es: "adverbio", en: "adverb" },
  pron: { es: "pronombre", en: "pronoun" },
  det: { es: "determinante", en: "determiner" },
  article: { es: "artículo", en: "article" },
  prep: { es: "preposición", en: "preposition" },
  conj: { es: "conjunción", en: "conjunction" },
  contraction: { es: "contracción", en: "contraction" },
  num: { es: "numeral", en: "number" },
  particle: { es: "partícula", en: "particle" },
  intj: { es: "interjección", en: "interjection" },
};

const GENDER_LABELS: Record<string, Bilingual> = {
  m: { es: "masculino", en: "masculine" },
  f: { es: "femenino", en: "feminine" },
  mf: { es: "masculino o femenino", en: "masculine or feminine" },
};

/**
 * What a part of speech from the content DB is called, with a noun's gender
 * ("noun", "f" → "sustantivo femenino", "feminine noun").
 */
export function posLabel(pos: string, gender: string | null = null): Bilingual {
  const label = POS_LABELS[pos] ?? { es: pos, en: pos };
  const sex = gender ? GENDER_LABELS[gender] : undefined;
  return sex ? { es: `${label.es} ${sex.es}`, en: `${sex.en} ${label.en}` } : label;
}

/**
 * What to say of a noun whose article hides its gender: "el agua", but
 * "agua fría". Null for every other word.
 */
export function articleNote(w: { article: string | null; gender: string | null }): Bilingual | null {
  return w.article === "el" && w.gender === "f" ? { es: "Lleva «el», pero es femenino", en: "It takes «el», but it is feminine" } : null;
}

/**
 * Font size for an answer button: Spanish definitions ("Edificación
 * destinada a vivienda") run far longer than English glosses ("house").
 */
export function textSize(text: string, normal = "text-2xl"): string {
  if (text.length > 60) return "text-base";
  if (text.length > 28) return "text-lg";
  return normal;
}

/** The same for a phrase on a card of its own: "a veces", or a whole sentence. */
export function phraseSize(text: string): string {
  if (text.length > 60) return "text-2xl phone:text-xl";
  if (text.length > 24) return "text-4xl phone:text-3xl";
  return "text-5xl phone:text-4xl";
}

/**
 * For the style of a `.fit-word` (app.css), which makes a line smaller when
 * its longest word would not fit: how many letters that word has. A phone's
 * columns are narrower than "desafortunadamente".
 */
export function fitWord(text: string): string {
  const longest = Math.max(1, ...text.split(/\s+/).map((word) => [...word].length));
  return `--letters: ${longest}`;
}

/**
 * Size and shape of the feedback pill, by the same lengths as textSize():
 * a short cheer is a big round pill, a sentence wraps in a rounded box.
 */
export function pillShape(text: string): string {
  return `${textSize(text)} ${text.length > 28 ? "rounded-3xl" : "rounded-full"}`;
}

/** What the kinds of round are called, by the types the backend logs (session/ in tilde-app). */
const GAME_LABELS: Record<string, Bilingual> = {
  choice: { es: "Elección", en: "Multiple choice" },
  listen: { es: "Escucha", en: "Listening" },
  listen_type: { es: "Dictado", en: "Dictation" },
  match: { es: "Parejas", en: "Pairs" },
  build: { es: "Construir", en: "Building sentences" },
  cloze: { es: "Huecos", en: "Fill the gap" },
  write: { es: "Escribir", en: "Writing" },
  article: { es: "El o la", en: "«El» or «la»" },
  phrase: { es: "Frases hechas", en: "Set phrases" },
  conjugation: { es: "Conjugación", en: "Verb forms" },
  speak: { es: "En voz alta", en: "Aloud" },
  review_card: { es: "Repasos", en: "Flash cards" },
};

/** The name of a kind of round; one this version doesn't know goes by its type. */
export function gameLabel(type: string): Bilingual {
  return GAME_LABELS[type] ?? { es: type, en: type };
}
