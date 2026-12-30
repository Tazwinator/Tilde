/**
 * The questions the player found unfair, in words: for the list in Ajustes,
 * and to copy from there. No runtime imports: `node --test` loads it as it is.
 */
import type { Disputed } from "./contract";

const REASONS: Record<string, string> = {
  also_right: "Mi respuesta también vale",
  not_heard: "No se oía bien",
};

export interface DisputedText {
  reason: string;
  /** what was asked */
  asked: string;
  /** the answers there were to choose from; empty for a round without any */
  options: string[];
  expected: string | null;
  given: string | null;
}

// The question may be from an older Tilde, or a newer one whose backup was
// restored here: a field that isn't there is left out, never an error.
const text = (v: unknown): string => (typeof v === "string" ? v : "");
const texts = (v: unknown): string[] => (Array.isArray(v) ? v.filter((x) => typeof x === "string") : []);
const both = (es: string, en: string): string => [es, en].filter((s) => s !== "").join(" · ");

export function describeDisputed(d: Disputed): DisputedText {
  const q = d.question ?? {};
  const options = texts(q.options);
  const expected = typeof q.answerIndex === "number" ? options[q.answerIndex] : text(q.answer) || text(q.article);
  let asked = "";
  // a question about a set phrase is one of two kinds of round
  switch (d.roundType === "phrase" ? text(q.type) : d.roundType) {
    case "article":
      asked = both(`¿«El» o «la»? ___ ${text(q.noun)}`, text(q.gloss));
      break;
    case "choice":
      // the prompt may be English or, with "Español primero", a definition
      asked = `${q.promptLang === "es" ? "¿Qué" : "¿Qué palabra"} significa «${text(q.prompt)}»?`;
      break;
    case "listen":
      asked = `«${text(q.es)}», de oído`;
      break;
    case "listen_type":
      asked = "Una frase, de oído";
      break;
    case "build":
      asked = text(q.sentenceEn);
      break;
    case "cloze":
      asked = both(text(q.sentenceEs), text(q.sentenceEn));
      break;
    case "write":
      asked = both(`Escribir «${text(q.meaning)}»`, text(q.sentenceEs));
      break;
    case "conjugation":
      asked = `${text(q.person)} ___ (${text(q.verb)} · ${text(q.tense)})`;
      break;
    case "match":
      asked = (Array.isArray(q.pairs) ? q.pairs : []).map((p) => `${text(p?.es)} = ${text(p?.en)}`).join("; ");
      break;
  }
  return { reason: REASONS[d.reason] ?? d.reason, asked, options, expected: expected || null, given: d.given || null };
}

/** One question as plain text, to paste somewhere else. */
export function disputedAsText(d: Disputed, label: string, date: string): string {
  const { reason, asked, options, expected, given } = describeDisputed(d);
  return [
    `${label} · ${date} · ${reason}`,
    asked,
    options.length > 0 && `Opciones: ${options.join(" / ")}`,
    expected && `Tilde esperaba: ${expected}`,
    given && `Mi respuesta: ${given}`,
  ]
    .filter(Boolean)
    .join("\n");
}
