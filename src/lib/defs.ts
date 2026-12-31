import type { WordCard, WordHit } from "./contract";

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

const POS_LABELS: Record<string, string> = {
  noun: "sustantivo",
  verb: "verbo",
  adj: "adjetivo",
  adv: "adverbio",
  pron: "pronombre",
  det: "determinante",
  article: "artículo",
  prep: "preposición",
  conj: "conjunción",
  contraction: "contracción",
  num: "numeral",
  particle: "partícula",
  intj: "interjección",
};

const GENDER_LABELS: Record<string, string> = {
  m: "masculino",
  f: "femenino",
  mf: "masculino o femenino",
};

/**
 * Spanish label for a part of speech from the content DB, with a noun's
 * gender ("noun", "f" → "sustantivo femenino").
 */
export function posLabel(pos: string, gender: string | null = null): string {
  const label = POS_LABELS[pos] ?? pos;
  return gender && GENDER_LABELS[gender] ? `${label} ${GENDER_LABELS[gender]}` : label;
}

/**
 * What to say of a noun whose article hides its gender: "el agua", but
 * "agua fría". Null for every other word.
 */
export function articleNote(w: { article: string | null; gender: string | null }): string | null {
  return w.article === "el" && w.gender === "f" ? "Lleva «el», pero es femenino" : null;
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
export const GAME_LABELS: Record<string, string> = {
  choice: "Elección",
  listen: "Escucha",
  listen_type: "Dictado",
  match: "Parejas",
  build: "Construir",
  cloze: "Huecos",
  write: "Escribir",
  article: "El o la",
  phrase: "Frases hechas",
  conjugation: "Conjugación",
  speak: "En voz alta",
  review_card: "Repasos",
};
