// Wording helpers for the UI's Spanish. No `$lib` imports at runtime, so
// `node --test` can load this file as it is.
import type { Bilingual } from "./contract";

/** The noun a count takes: the singular only for one (zero takes the plural). */
function nounFor(n: number, one: string, many: string): string {
  return n === 1 ? one : many;
}

/** A count with its noun: "1 palabra", "2 palabras", and "0 palabras". */
export function plural(n: number, one: string, many: string): string {
  return `${n} ${nounFor(n, one, many)}`;
}

/** The steps of `commonness`, and how Spanish writes them. */
const AMONG: [number, string][] = [
  [100, "100"],
  [500, "500"],
  [1000, "1.000"],
  [2500, "2.500"],
  [5000, "5.000"],
];

/**
 * How common a word is, from its place among the commonest, in words that need
 * no explaining. Not A1 to C2: those say what a person can do, and no word has
 * one.
 */
export function commonness(rank: number): Bilingual {
  const step = AMONG.find(([most]) => rank <= most);
  if (!step) return { es: "menos usada", en: "used less often" };
  return { es: `entre las ${step[1]} más usadas`, en: `one of the ${step[1].replace(".", ",")} most used` };
}

/**
 * A session's length as its summary shows it, the number apart from its unit
 * (they are set on two lines). Whole minutes, rounded down as Home's total
 * is: rounded to the nearest, the summary said 3 where Home then added 2.
 * Less than a minute is "<1", not 0.
 */
export function sessionMinutes(minutes: number): { count: string; unit: Bilingual } {
  const n = Math.floor(minutes);
  // "<1" is less than one, and takes the singular all the same
  const one = Math.max(1, n);
  return { count: minutes < 1 ? "<1" : String(n), unit: { es: nounFor(one, "minuto", "minutos"), en: nounFor(one, "minute", "minutes") } };
}

/**
 * What a summary's accuracy ring says, and how much of it is filled (0 to 1;
 * null draws no arc at all). Intro cards are not answers, so a session can
 * end without one: that is "no answers", a dash in an empty ring, and not 0%
 * right.
 */
export function accuracyRing(rounds: number, accuracy: number): { label: string; fill: number | null } {
  if (rounds === 0) return { label: "—", fill: null };
  return { label: `${Math.round(accuracy * 100)}%`, fill: Math.min(1, Math.max(0, accuracy)) };
}

/** When a card comes up again, from days as a fraction: "ya", "en 5 h", "en 2 días", "en 6 meses". */
export function dueIn(days: number): Bilingual {
  if (days < 1 / 24) return { es: "ya", en: "now" };
  const say = (n: number, es: [string, string], en: [string, string]) => ({ es: `en ${plural(n, ...es)}`, en: `in ${plural(n, ...en)}` });
  if (days < 1) return say(Math.max(1, Math.round(days * 24)), ["h", "h"], ["h", "h"]);
  if (days < 30) return say(Math.max(1, Math.round(days)), ["día", "días"], ["day", "days"]);
  if (days < 365) return say(Math.round(days / 30), ["mes", "meses"], ["month", "months"]);
  return say(Math.round(days / 365), ["año", "años"], ["year", "years"]);
}
