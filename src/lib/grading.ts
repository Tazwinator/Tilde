/**
 * Answer checking. "ñ" is always its own letter ("ano" is not "año"). Accent
 * marks can matter — in conjugation "habló" and "hablo" are different forms —
 * so each round decides what to do with an answer that only misses accents.
 */

export type Verdict = "right" | "accents" | "wrong";

/**
 * Lowercase, punctuation removed (¿ ¡ « » “ ” … too), spaces collapsed. Keeps accents.
 * `graded_as` in crates/tilde-app/src/session/rounds.rs does the same in Rust, so that a
 * sentence-building round is never dealt in an order this would call right:
 * change one, change the other.
 */
export function norm(s: string): string {
  return s
    .normalize("NFC")
    .toLowerCase()
    .replace(/[\p{P}\p{S}]/gu, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** norm() without accent marks (á → a, ü → u). The tilde of ñ (U+0303) stays. */
function withoutAccents(s: string): string {
  return norm(s)
    .normalize("NFD")
    .replace(/[̀-̂̄-ͯ]/g, "")
    .normalize("NFC");
}

export function grade(typed: string, answer: string): Verdict {
  if (norm(typed) === norm(answer)) return "right";
  if (withoutAccents(typed) === withoutAccents(answer)) return "accents";
  return "wrong";
}

/**
 * grade() for a single word. Whoever writes "el perro" for "perro" knows the
 * word, and has said more than was asked. Whether it is "el" is a question of
 * its own, asked elsewhere.
 */
export function gradeWord(typed: string, answer: string): Verdict {
  const verdict = grade(typed, answer);
  return verdict === "wrong" ? grade(norm(typed).replace(/^(el|la|los|las|un|una|unos|unas) /, ""), answer) : verdict;
}

/**
 * Whether `form`, the word a dictation practises, is in what was typed, so
 * that a slip in some other word of the sentence isn't held against this one.
 * Accents don't count, as in the sentence as a whole. Null when the sentence
 * itself doesn't have it as a word of its own: then nobody can tell.
 */
export function wroteWord(typed: string, form: string, sentence: string): boolean | null {
  const has = (text: string) => withoutAccents(text).split(" ").includes(withoutAccents(form));
  return has(sentence) ? has(typed) : null;
}

/**
 * grade() for a verb form. There an accent can make all the difference:
 * "hablo" is I speak, "habló" is they spoke. `twins` are the verb's other
 * forms that only the accents tell from the answer: one of those is wrong,
 * and any other slip with an accent is no more than that.
 */
export function gradeForm(typed: string, answer: string, twins: readonly string[]): Verdict {
  const verdict = grade(typed, answer);
  return verdict === "accents" && twins.some((twin) => norm(twin) === norm(typed)) ? "wrong" : verdict;
}
