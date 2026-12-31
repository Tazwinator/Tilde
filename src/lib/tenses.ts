// What the screens say about the verb tenses. No `$lib` imports at runtime,
// so `node --test` can load this file as it is.
//
// The Spanish is there to be read by somebody who is learning it: short
// sentences, common words. The English is what a tap on "EN" shows.
import type { Bilingual, TenseInfo, TenseList } from "./contract";

export interface TenseText {
  name: Bilingual;
  /** when it is used */
  use: Bilingual;
  /** a sentence that has it */
  example: Bilingual;
}

/** By the keys of TENSES in crates/tilde-app/src/tenses.rs. */
export const TENSE_TEXTS: Record<string, TenseText> = {
  presente: {
    name: { es: "Presente", en: "Present" },
    use: { es: "Para hablar de ahora, y de lo que haces siempre.", en: "To talk about now, and about what you always do." },
    example: { es: "Como pan todos los días.", en: "I eat bread every day." },
  },
  perfecto: {
    name: { es: "Pretérito perfecto", en: "Present perfect" },
    use: { es: "Para lo que ha pasado hoy, o en tu vida hasta ahora.", en: "For what has happened today, or in your life until now." },
    example: { es: "Hoy he comido pan.", en: "Today I have eaten bread." },
  },
  pretérito: {
    name: { es: "Pretérito", en: "Past" },
    use: { es: "Para algo que pasó y terminó: ayer, el año pasado.", en: "For something that happened and ended: yesterday, last year." },
    example: { es: "Ayer comí pan.", en: "Yesterday I ate bread." },
  },
  imperfecto: {
    name: { es: "Imperfecto", en: "Imperfect" },
    use: { es: "Para cómo eran las cosas antes, o lo que hacías siempre.", en: "For how things used to be, or what you always did." },
    example: { es: "De niño comía mucho pan.", en: "As a child I used to eat a lot of bread." },
  },
  futuro: {
    name: { es: "Futuro", en: "Future" },
    use: { es: "Para lo que va a pasar.", en: "For what is going to happen." },
    example: { es: "Mañana comeré pan.", en: "Tomorrow I will eat bread." },
  },
  condicional: {
    name: { es: "Condicional", en: "Conditional" },
    use: { es: "Para decir qué harías, y para pedir algo con educación.", en: "To say what you would do, and to ask for something politely." },
    example: { es: "Comería pan, pero no hay.", en: "I would eat bread, but there isn't any." },
  },
  imperativo: {
    name: { es: "Imperativo", en: "Imperative" },
    use: { es: "Para decir a alguien que haga algo.", en: "To tell somebody to do something." },
    example: { es: "¡Come pan!", en: "Eat bread!" },
  },
  subjuntivo: {
    name: { es: "Subjuntivo", en: "Subjunctive" },
    use: { es: "Para deseos, dudas y emociones, casi siempre después de «que».", en: "For wishes, doubts and feelings, nearly always after “que”." },
    example: { es: "Quiero que comas pan.", en: "I want you to eat bread." },
  },
};

/** The forms that content.db has under another name than TENSE_TEXTS, or that aren't practised. */
const OTHER_FORMS: Record<string, string> = {
  "subjuntivo presente": "present subjunctive",
  "subjuntivo imperfecto": "imperfect subjunctive",
  gerundio: "gerund, the -ing form",
  participio: "past participle",
};

/** The English of a tense by the Spanish name that a round and a word's page give it. */
export function tenseEnglish(name: string): string {
  const known = Object.values(TENSE_TEXTS).find((text) => text.name.es.toLowerCase() === name);
  return known?.name.en.toLowerCase() ?? OTHER_FORMS[name] ?? name;
}

/** The persons of a verb, as the forms in content.db name them. */
export const PERSONS: Record<string, string> = {
  yo: "I",
  tú: "you (a friend)",
  "él/ella/usted": "he, she, you (formal)",
  usted: "you (formal)",
  nosotros: "we",
  vosotros: "you all (friends)",
  "ellos/ellas/ustedes": "they, you all (formal)",
  ustedes: "you all (formal)",
};

/** The name of a tense in the middle of a sentence: "el pretérito perfecto". */
export function tenseNamed(key: string): string {
  return `el ${(TENSE_TEXTS[key]?.name.es ?? key).toLowerCase()}`;
}

/** "open"; the first that isn't is "next", and the ones after it come "later". */
export type TenseState = "open" | "next" | "later";

export function tenseState(list: TenseList, tense: TenseInfo): TenseState {
  if (tense.open) return "open";
  return nextTense(list)?.key === tense.key ? "next" : "later";
}

/** The first tense that isn't open; null once they all are. */
export function nextTense(list: TenseList): TenseInfo | null {
  return list.tenses.find((t) => !t.open) ?? null;
}

/** The next tense, if the player has met enough words for it: Home proposes it then. */
export function tenseToPropose(list: TenseList): TenseInfo | null {
  const next = nextTense(list);
  return next && list.wordsMet >= next.words ? next : null;
}

/** What a tense that isn't open is waiting for. */
export function waitingFor(list: TenseList, tense: TenseInfo): Bilingual {
  if (list.wordsMet < tense.words) {
    const met = list.wordsMet === 1 ? "1 palabra" : `${list.wordsMet} palabras`;
    return {
      es: `Es mejor esperar a tener unas ${tense.words} palabras. Ahora tienes ${met}.`,
      en: `It's better to wait until you have about ${tense.words} words. You have ${list.wordsMet} now.`,
    };
  }
  const before = nextTense(list);
  if (before && before.key !== tense.key) {
    return {
      es: `Ya tienes bastantes palabras. Antes viene ${tenseNamed(before.key)}.`,
      en: `You have enough words already. The ${TENSE_TEXTS[before.key]?.name.en.toLowerCase()} comes first.`,
    };
  }
  return { es: "Ya tienes bastantes palabras. ¡Es buen momento!", en: "You have enough words already. It's a good moment!" };
}

/** What the summary of a check says. */
export function checkResult(key: string, passed: boolean, correct: number): { title: Bilingual; text: Bilingual } {
  const name = tenseNamed(key);
  const en = TENSE_TEXTS[key]?.name.en.toLowerCase() ?? key;
  if (passed) {
    return {
      title: { es: "¡Tiempo abierto! 🔓", en: "Tense open!" },
      text: {
        es: `Ya tienes abierto ${name}. Desde ahora sale en las frases y en los juegos.`,
        en: `The ${en} is open now. From now on it comes up in the sentences and in the games.`,
      },
    };
  }
  return {
    title: { es: "Todavía no 🌱", en: "Not yet" },
    text: {
      es: `${correct} de 5. Puedes probar otra vez, o abrir ${name} de todos modos en Gramática.`,
      en: `${correct} out of 5. You can try again, or open the ${en} anyway in Grammar.`,
    },
  };
}
