// What the screens say about the mini stories, and what they need to read
// one. No `$lib` imports at runtime, so `node --test` can load this file as
// it is.
//
// As in tenses.ts, the Spanish is for somebody who is learning it, and the
// English is one tap away.
import type { Bilingual, StoryInfo, StoryPiece, StorySentence } from "./contract";
import { TENSE_TEXTS } from "./tenses.ts";

/** "ready" is an easy read by now; "later" can be opened all the same. */
export type StoryState = "finished" | "ready" | "later";

export function storyState(story: StoryInfo): StoryState {
  if (story.finishedAt !== null) return "finished";
  return story.ready ? "ready" : "later";
}

/** The share of a story's words the player has met. Rounded down: 94.9 % is not yet the 95 % it takes. */
export function knownPercent(story: StoryInfo): number {
  return Math.floor(story.known * 100 + 1e-9);
}

/** The share it takes: READY in crates/tilde-app/src/stories.rs. */
const READY_PERCENT = 95;

/** What a story that isn't an easy read yet is waiting for; null for one that is. */
export function storyWaitsFor(story: StoryInfo): Bilingual | null {
  if (story.ready) return null;
  if (knownPercent(story) < READY_PERCENT) {
    return {
      es: `Es mejor esperar a conocer el ${READY_PERCENT}\u00a0%. Cada sesión te trae palabras nuevas.`,
      en: `It's better to wait until you know ${READY_PERCENT}%. Every session brings you new words.`,
    };
  }
  const names = (lang: "es" | "en", and: string) => {
    const all = story.closedTenses.map((key) => (TENSE_TEXTS[key]?.name[lang] ?? key).toLowerCase());
    return all.length > 1 ? `${all.slice(0, -1).join(", ")} ${and} ${all[all.length - 1]}` : all[0];
  };
  const one = story.closedTenses.length === 1;
  return {
    es: `Tiene verbos en ${names("es", "y")}. ${one ? "Ese tiempo se abre" : "Esos tiempos se abren"} en Gramática.`,
    en: `It has verbs in the ${names("en", "and")}. ${one ? "That tense opens" : "Those tenses open"} in Gramática.`,
  };
}

/** The first story that is an easy read by now and hasn't been read: Home proposes it. */
export function storyToPropose(stories: StoryInfo[]): StoryInfo | null {
  return stories.find((story) => storyState(story) === "ready") ?? null;
}

/** The stories of each level, in the order they come in. */
export function byLevel(stories: StoryInfo[]): { level: number; stories: StoryInfo[] }[] {
  const levels: { level: number; stories: StoryInfo[] }[] = [];
  for (const story of stories) {
    const last = levels[levels.length - 1];
    if (last?.level === story.level) last.stories.push(story);
    else levels.push({ level: story.level, stories: [story] });
  }
  return levels;
}

/**
 * Whether the words that are new to the player are worth marking in a text.
 * Where most of them are, the marks would say nothing and get in the way.
 */
export function marksNewWords(story: StoryInfo): boolean {
  return story.known >= 0.8;
}

/** A piece of a story's text; the words that can be tapped are numbered through the whole of it. */
export interface NumberedPiece extends StoryPiece {
  n: number | null;
}

export interface NumberedSentence {
  /** the sentence's place among all of the story's */
  n: number;
  es: string;
  en: string;
  /** all of it but the last word */
  start: NumberedPiece[];
  /** the last word and what follows it, which stay on one line with the sentence's "EN" */
  end: NumberedPiece[];
}

export function numbered(paragraphs: StorySentence[][]): NumberedSentence[][] {
  let sentence = 0;
  let word = 0;
  return paragraphs.map((sentences) =>
    sentences.map(({ es, en, pieces }) => {
      const all = pieces.map((piece) => ({ ...piece, n: piece.wordId === null ? null : word++ }));
      const last = all.findLastIndex((piece) => /\p{L}/u.test(piece.text));
      return { n: sentence++, es, en, start: all.slice(0, last), end: all.slice(last) };
    }),
  );
}

/** A question as far as the player has got with it: the options picked in vain, and whether it is answered. */
export interface Answering {
  missed: number[];
  solved: boolean;
}

/** The questions answered right at once, which is what earns the XP. A miss costs nothing but that. */
export function rightAtOnce(answers: Answering[]): number {
  return answers.filter((a) => a.solved && a.missed.length === 0).length;
}

/**
 * A sentence as the voice should read it. The dashes of a dialogue are for
 * the eye: "—Bien —dice—." is said "Bien, dice."
 */
export function spoken(es: string): string {
  return es
    .replace(/^—\s*/, "")
    .replace(/([.,;:!?…])\s*—\s*/g, "$1 ")
    .replace(/\s*—\s*(?=[.,;:!?…])/g, "")
    .replace(/\s*—\s*/g, ", ")
    .replace(/[«»]/g, "")
    .replace(/([!?…])\./g, "$1")
    .trim();
}

/** Counts the time that a story is in front of the player, and not in a tab behind another. */
export function createStopwatch(now: () => number) {
  let total = 0;
  let since: number | null = null;
  return {
    run() {
      since ??= now();
    },
    pause() {
      if (since !== null) total += now() - since;
      since = null;
    },
    ms: () => Math.round(total + (since === null ? 0 : now() - since)),
  };
}
