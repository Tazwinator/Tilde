// What the screens say about what the player can do by now. No `$lib` imports
// at runtime, so `node --test` can load this file as it is.
//
// Nothing here asks for anything: what is there is said, and what isn't yet
// is never called missing or late. The Spanish is for somebody who is
// learning it; the English is what a tap on "EN" shows.
import type { Bilingual, Lasted, Progress, ReadNow, Situation, StuckWord } from "./contract";
import { plural } from "./format.ts";

const DAY = 86_400;

/** How long ago that was, as it goes on after "que conociste". */
export function ago(days: number): Bilingual {
  if (days < 1) return { es: "hoy", en: "today" };
  if (days < 2) return { es: "ayer", en: "yesterday" };
  const [n, es, en] =
    days < 14
      ? [days, ["día", "días"], ["day", "days"]]
      : days < 60
        ? [days / 7, ["semana", "semanas"], ["week", "weeks"]]
        : days < 730
          ? [days / 30, ["mes", "meses"], ["month", "months"]]
          : [days / 365, ["año", "años"], ["year", "years"]];
  const count = Math.floor(n);
  return { es: `hace ${plural(count, es[0], es[1])}`, en: `${plural(count, en[0], en[1])} ago` };
}

/** One thing the card on Home says first; the player can go from one to the next. */
export interface Slide {
  /** a small line that the title goes on from */
  lead: Bilingual | null;
  title: Bilingual;
  /** a sentence to read and to listen to */
  sentence: Bilingual | null;
  note: Bilingual | null;
  /** since today or yesterday */
  isNew: boolean;
  /** words to show where there is no sentence yet */
  words: string[];
}

function ofSentence(read: ReadNow): Slide {
  const met = ago(read.metDaysAgo ?? 0);
  return {
    lead: null,
    title: { es: "Ya puedes leer esto", en: "You can read this now" },
    sentence: read,
    note:
      read.word === null
        ? { es: "Con palabras que ya conocías.", en: "With words you already knew." }
        : read.metDaysAgo === 0
          ? { es: `Gracias a «${read.word}», que has conocido hoy.`, en: `Thanks to “${read.word}”, which you met today.` }
          : { es: `Gracias a «${read.word}», que conociste ${met.es}.`, en: `Thanks to “${read.word}”, which you met ${met.en}.` },
    isNew: false,
    words: [],
  };
}

function ofSituation(situation: Situation, isNew: boolean): Slide {
  return {
    lead: { es: "Ya tienes las palabras para…", en: "You now have the words to…" },
    title: situation.title,
    sentence: situation.sentences[0] ?? null,
    note: null,
    isNew,
    words: [],
  };
}

/**
 * What the card on Home says, one after another: a situation that became the
 * player's today or yesterday, then sentences they can read now, with the
 * other situations between them. `now` is in Unix seconds.
 */
export function slides(progress: Progress, now: number): Slide[] {
  const mine = mineFirst(progress.situations);
  const isNew = (s: Situation) => s.since !== null && now - s.since < 1.5 * DAY;
  const all = mine.filter(isNew).slice(0, 2).map((s) => ofSituation(s, true));
  const others = mine.filter((s) => !isNew(s)).slice(0, 3);
  progress.sentences.forEach((sentence, i) => {
    all.push(ofSentence(sentence));
    if (i < others.length) all.push(ofSituation(others[i], false));
  });
  if (all.length > 0) return all;

  if (progress.right > 0) {
    return [
      {
        lead: null,
        title: {
          es: `Ya has acertado ${plural(progress.right, "palabra", "palabras")}`,
          en: `You have got ${plural(progress.right, "word", "words")} right already`,
        },
        sentence: null,
        note: null,
        isNew: false,
        words: progress.fresh,
      },
    ];
  }
  // nothing answered yet: how near the first thing is
  const first = progress.situations[0];
  const count = first.words.length;
  return [
    {
      lead: null,
      title: { es: "Tu español empieza aquí", en: "Your Spanish starts here" },
      sentence: first.sentences[0],
      note: {
        es: `Con ${count} palabras ya podrás ${first.title.es}.`,
        en: `With ${count} words you'll be able to ${first.title.en}.`,
      },
      isNew: false,
      words: [],
    },
  ];
}

/** What to say of words that haven't had a second day; null if there is something better to say. */
export function waitingForAnotherDay(progress: Progress): Bilingual | null {
  if (progress.stuck > 0 || progress.right === 0) return null;
  const { right } = progress;
  if (right === 1) {
    return {
      es: "Has acertado 1 palabra. Otro día veremos si se te ha quedado.",
      en: "You've got 1 word right. Another day we'll see whether it has stuck.",
    };
  }
  return {
    es: `Has acertado ${right} palabras. Otro día veremos cuáles se te han quedado.`,
    en: `You've got ${right} words right. Another day we'll see which ones have stuck.`,
  };
}

/** By the days of `Lasted`: how long, at the least. */
const LASTED: Record<number, Bilingual> = {
  7: { es: "una semana", en: "a week" },
  30: { es: "un mes", en: "a month" },
  90: { es: "tres meses", en: "three months" },
  365: { es: "un año", en: "a year" },
};

/** A number and what it counts. */
export interface Tile {
  count: number;
  text: Bilingual;
}

/** How many words have stuck, and how many of them for the longest: three numbers at most, and never a zero. */
export function tiles(progress: Progress): Tile[] {
  if (progress.stuck === 0) return [];
  const one = progress.stuck === 1;
  const stuck: Tile = {
    count: progress.stuck,
    text: {
      es: one ? "palabra se te ha quedado" : "palabras se te han quedado",
      en: one ? "word has stuck" : "words have stuck",
    },
  };
  const longest = progress.lasted.filter((l) => l.days in LASTED).slice(-2);
  const text = ({ days, words }: Lasted): Bilingual => ({
    es: `${words === 1 ? "lleva" : "llevan"} ya ${LASTED[days].es} contigo`,
    en: `${words === 1 ? "has" : "have"} been with you for ${LASTED[days].en} now`,
  });
  return [stuck, ...longest.map((l) => ({ count: l.words, text: text(l) }))];
}

/** The situations the player has, the newest first; those they had before Tilde come last. */
export function mineFirst(situations: Situation[]): Situation[] {
  return situations.filter((s) => s.mine).sort((a, b) => (b.since ?? 0) - (a.since ?? 0));
}

/** How far the player is with a situation that isn't theirs yet: its words
 * they have got right by now, or that only another day is missing, or a tense. */
export function soFar(situation: Situation): Bilingual {
  const { words } = situation;
  const right = words.filter((w) => w.state !== "missing").length;
  if (right === words.length) return { es: "casi", en: "almost" };
  return {
    es: `${right} de ${plural(words.length, "palabra", "palabras")}`,
    en: `${right} of ${plural(words.length, "word", "words")}`,
  };
}

/** The situations the player is nearest to, the nearest first. */
export function nearest(situations: Situation[], count: number): Situation[] {
  // a word that was right today is half-way there, and a tense takes a while
  const away = (s: Situation) =>
    s.words.reduce((sum, w) => sum + (w.state === "missing" ? 1 : w.state === "fresh" ? 0.5 : 0), s.closedTense ? 4 : 0);
  return situations
    .filter((s) => !s.mine)
    .sort((a, b) => away(a) - away(b))
    .slice(0, count);
}

/** The words of a situation that no answer has shown: the player, or the placement quiz, said they knew them. */
export function countedOn(situation: Situation): Bilingual | null {
  const words = situation.words.filter((w) => w.state === "assumed").map((w) => `«${w.lemma}»`);
  if (words.length === 0) return null;
  if (words.length === situation.words.length) {
    return { es: "Son palabras que ya conocías.", en: "These are words you already knew." };
  }
  if (words.length > 3) return { es: "Algunas palabras ya las conocías.", en: "Some of the words you already knew." };
  // "madre e hijo": before the sound of an i, "y" is "e"
  const es = words.join(", ").replace(/, («h?[ií](?!e)[^,]*)$/, " e $1").replace(/, ([^,]+)$/, " y $1");
  const en = words.join(", ").replace(/, ([^,]+)$/, " and $1").replaceAll("«", "“").replaceAll("»", "”");
  return { es: `Creemos que ya conocías ${es}.`, en: `We think you already knew ${en}.` };
}

/** Words that have stuck for about as long. */
export interface Shelf {
  title: Bilingual;
  words: StuckWord[];
}

/** The words that have stuck, on shelves by how long they have; no shelf is empty. */
export function shelves(words: StuckWord[]): Shelf[] {
  const from = [
    { days: 365, title: { es: "Un año o más", en: "A year or more" } },
    { days: 90, title: { es: "Tres meses o más", en: "Three months or more" } },
    { days: 30, title: { es: "Un mes o más", en: "A month or more" } },
    { days: 7, title: { es: "Una semana o más", en: "A week or more" } },
    { days: 0, title: { es: "Menos de una semana", en: "Less than a week" } },
  ];
  return from
    .map(({ days, title }, i) => ({
      title,
      words: words.filter((w) => w.days >= days && (i === 0 || w.days < from[i - 1].days)),
    }))
    .filter((shelf) => shelf.words.length > 0);
}
