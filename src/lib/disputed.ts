/**
 * The questions the player found unfair, in words: for the list in Ajustes,
 * and to copy from there. No runtime imports: `node --test` loads it as it is.
 */
import type { Bilingual, Disputed } from "./contract";

const REASONS: Record<string, Bilingual> = {
  also_right: { es: "Mi respuesta también vale", en: "My answer is right too" },
  not_heard: { es: "No se oía bien", en: "I couldn't hear it well" },
};

export interface DisputedText {
  reason: Bilingual;
  /** what was asked; without English where the question has its own, or only the words it was about */
  asked: Bilingual;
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
  const same = (words: string): Bilingual => ({ es: words, en: "" });
  let asked = same("");
  // a question about a set phrase is one of two kinds of round
  switch (d.roundType === "phrase" ? text(q.type) : d.roundType) {
    case "article":
      asked = { es: both(`¿«El» o «la»? ___ ${text(q.noun)}`, text(q.gloss)), en: "«El» or «la»?" };
      break;
    case "choice":
      // the prompt may be English or, with "Español primero", a definition
      asked =
        q.promptLang === "es"
          ? { es: `¿Qué significa «${text(q.prompt)}»?`, en: `What does «${text(q.prompt)}» mean?` }
          : { es: `¿Qué palabra significa «${text(q.prompt)}»?`, en: `Which word means «${text(q.prompt)}»?` };
      break;
    case "listen":
      asked = { es: `«${text(q.es)}», de oído`, en: "by ear" };
      break;
    case "listen_type":
      asked = { es: "Una frase, de oído", en: "A sentence, by ear" };
      break;
    case "build":
      asked = same(text(q.sentenceEn));
      break;
    case "cloze":
      asked = same(both(text(q.sentenceEs), text(q.sentenceEn)));
      break;
    case "write":
      asked = { es: both(`Escribir «${text(q.meaning)}»`, text(q.sentenceEs)), en: `Write «${text(q.meaning)}»` };
      break;
    case "conjugation":
      asked = same(`${text(q.person)} ___ (${text(q.verb)} · ${text(q.tense)})`);
      break;
    case "match":
      asked = same((Array.isArray(q.pairs) ? q.pairs : []).map((p) => `${text(p?.es)} = ${text(p?.en)}`).join("; "));
      break;
  }
  return { reason: REASONS[d.reason] ?? { es: d.reason, en: d.reason }, asked, options, expected: expected || null, given: d.given || null };
}

/** One question as plain text, to paste somewhere else. */
export function disputedAsText(d: Disputed, label: string, date: string): string {
  const { reason, asked, options, expected, given } = describeDisputed(d);
  return [
    `${label} · ${date} · ${reason.es}`,
    asked.es,
    options.length > 0 && `Opciones: ${options.join(" / ")}`,
    expected && `Tilde esperaba: ${expected}`,
    given && `Mi respuesta: ${given}`,
  ]
    .filter(Boolean)
    .join("\n");
}
