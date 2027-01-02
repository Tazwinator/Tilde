/**
 * Answer checking. Whoever has an English keyboard types "ano" for "año" and
 * "arbol" for "árbol": that is a slip, which is shown and is no miss. Only in
 * a verb form an accent can make it one: "habló" and "hablo" are different
 * forms.
 */

/** `slip`: right, but for an accent, or an "n" that should be an "ñ". */
export type Verdict = "right" | "slip" | "wrong";

/**
 * Lowercase, punctuation removed (¿ ¡ « » “ ” … too), spaces collapsed. Keeps accents.
 * What takes no room on the page (a zero-width space) nobody can type: it goes too.
 * `graded_as` in crates/tilde-app/src/session/rounds.rs does the same in Rust, so that a
 * sentence-building round is never dealt in an order this would call right:
 * change one, change the other.
 */
export function norm(s: string): string {
  return s
    .normalize("NFC")
    .toLowerCase()
    .replace(/\p{Cf}/gu, "")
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

/**
 * norm() of what was typed, with an "ñ" for every "n" that stands where the
 * answer has one. Not the other way round: who types an "ñ" means it.
 */
function withEnyes(typed: string, answer: string): string {
  const [letters, wanted] = [[...norm(typed)], [...norm(answer)]];
  // of another length it is no slip, whatever its letters
  if (letters.length !== wanted.length) return letters.join("");
  return letters.map((letter, i) => (letter === "n" && wanted[i] === "ñ" ? "ñ" : letter)).join("");
}

export function grade(typed: string, answer: string): Verdict {
  if (norm(typed) === norm(answer)) return "right";
  return withoutAccents(withEnyes(typed, answer)) === withoutAccents(answer) ? "slip" : "wrong";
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
 * A slip in the word itself doesn't count either, as in the sentence as a
 * whole. Null when the sentence itself doesn't have it as a word of its own:
 * then nobody can tell.
 */
export function wroteWord(typed: string, form: string, sentence: string): boolean | null {
  const has = (text: string) => norm(text).split(" ").some((word) => grade(word, form) !== "wrong");
  return has(sentence) ? has(typed) : null;
}

/**
 * What was typed for a verb form, without the person in front of it: "yo
 * hablo" is "hablo", if it is "yo" that was asked for. `person` is as the
 * round has it, "él/ella/usted".
 */
function formOf(typed: string, answer: string, person: string): string {
  if (grade(typed, answer) !== "wrong") return typed;
  const [first, ...rest] = norm(typed).split(" ");
  const own = person.split("/").flatMap((who) => (who.endsWith("otros") ? [who, who.replace(/os$/, "as")] : [who]));
  return rest.length > 0 && own.some((who) => withoutAccents(who) === withoutAccents(first)) ? rest.join(" ") : typed;
}

/**
 * The other form of the verb that was typed, when only an accent tells it
 * from the answer: "hablo" is I speak, "habló" is they spoke. `twins` are all
 * the forms that are as close to the answer as that. Null if it is none.
 */
export function otherForm(typed: string, answer: string, twins: readonly string[], person = ""): string | null {
  // "enseno" for "enseñó" is "enseño", which is another form
  const meant = withEnyes(formOf(typed, answer, person), answer);
  return twins.find((twin) => norm(twin) === meant) ?? null;
}

/** grade() for a verb form. Another form is wrong; any other slip is no more than that. */
export function gradeForm(typed: string, answer: string, twins: readonly string[], person = ""): Verdict {
  const verdict = grade(formOf(typed, answer, person), answer);
  return verdict === "slip" && otherForm(typed, answer, twins, person) !== null ? "wrong" : verdict;
}
