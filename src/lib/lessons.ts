// What the screens say about the grammar lessons. No `$lib` imports at
// runtime, so `node --test` can load this file as it is. The lessons
// themselves are in crates/tilde-app/lessons/.
import type { Bilingual, LessonInfo } from "./contract";

/** The first that isn't finished is "next", and the ones after it come "later". */
export type LessonState = "done" | "next" | "later";

/** The first lesson that isn't finished; null once they all are. */
export function nextLesson(list: LessonInfo[]): LessonInfo | null {
  return list.find((l) => !l.finished) ?? null;
}

export function lessonState(list: LessonInfo[], lesson: LessonInfo): LessonState {
  if (lesson.finished) return "done";
  return nextLesson(list)?.id === lesson.id ? "next" : "later";
}

/** Whether the player has met the words of all it would ask. */
export function isReadable(lesson: LessonInfo): boolean {
  return lesson.readable >= lesson.questions;
}

/** The next lesson, if the player can read it by now: Home proposes it then. */
export function lessonToPropose(list: LessonInfo[]): LessonInfo | null {
  const next = nextLesson(list);
  return next && isReadable(next) ? next : null;
}

/** What a lesson that isn't finished is waiting for. */
export function lessonWaitingFor(list: LessonInfo[], lesson: LessonInfo): Bilingual {
  if (!isReadable(lesson)) {
    const { readable, questions } = lesson;
    return {
      es: `Es mejor esperar un poco: tiene palabras que todavía no conoces. Ahora puedes leer ${readable} de las ${questions} preguntas.`,
      en: `It's better to wait a little: it has words you don't know yet. You can read ${readable} of the ${questions} questions now.`,
    };
  }
  const before = nextLesson(list);
  if (before && before.id !== lesson.id) {
    return {
      es: `Ya conoces sus palabras. Antes viene «${before.title.es}».`,
      en: `You know its words already. “${before.title.en}” comes first.`,
    };
  }
  return { es: "Ya conoces todas sus palabras. ¡Es buen momento!", en: "You know all its words already. It's a good moment!" };
}

/** What the summary of a lesson says. `opened` is the tense that it opened, by name. */
export function lessonResult(
  correct: number,
  answered: number,
  opened: Bilingual | null,
): { title: Bilingual; text: Bilingual; readAgain: boolean } {
  // nothing that counts, because it was all taken back, is no bad result
  const readAgain = correct * 5 < answered * 3;
  const text: Bilingual = readAgain
    ? {
        es: `${correct} de ${answered}. Al principio es difícil. Puedes leer la lección otra vez cuando quieras.`,
        en: `${correct} out of ${answered}. It is hard at first. You can read the lesson again whenever you like.`,
      }
    : {
        es: "Dentro de unos días vuelve en tus sesiones, para no olvidarla.",
        en: "It comes back in your sessions in a few days, so that it isn't forgotten.",
      };
  if (opened) {
    text.es += ` Y ya tienes abierto un tiempo nuevo: ${opened.es.toLowerCase()}.`;
    text.en += ` And you have a new tense open: ${opened.en.toLowerCase()}.`;
  }
  return { title: { es: readAgain ? "Lección hecha 🌱" : "¡Lección hecha! 🧩", en: "Lesson done!" }, text, readAgain };
}

/** A text of a lesson in pieces: what is between *asterisks* stands out. */
export function pieces(text: string): { text: string; strong: boolean }[] {
  return text
    .split("*")
    .map((piece, i) => ({ text: piece, strong: i % 2 === 1 }))
    .filter((piece) => piece.text !== "");
}
