// What the screens say about missions and party pieces, and what they need
// to practise a text by heart. No `$lib` imports at runtime, so `node --test`
// can load this file as it is. The texts themselves are in
// crates/tilde-app/life/.
//
// As in tenses.ts, the Spanish is for somebody who is learning it, and the
// English is one tap away. Nothing in here may press the player: no dates, no
// counting of what was left undone.
import type { Bilingual, How, MissionInfo, Missions, Piece, PieceLine, Place } from "./contract";

export const PLACES: { id: Place; emoji: string; name: Bilingual }[] = [
  { id: "casa", emoji: "🏠", name: { es: "En casa", en: "At home" } },
  { id: "mesa", emoji: "🍽️", name: { es: "En la mesa", en: "At the table" } },
  { id: "fuera", emoji: "☕", name: { es: "Por ahí", en: "Out and about" } },
  { id: "aprender", emoji: "💡", name: { es: "Para aprender", en: "For learning" } },
  { id: "solo", emoji: "🪞", name: { es: "A solas", en: "On your own" } },
];

export function placeOf(mission: MissionInfo) {
  return PLACES.find((p) => p.id === mission.place) ?? PLACES[0];
}

/** How it went. None of them is a bad answer: all three said it. */
export const HOWS: { id: How; emoji: string; name: Bilingual }[] = [
  { id: "well", emoji: "😄", name: { es: "Muy bien", en: "Very well" } },
  { id: "so_so", emoji: "🙂", name: { es: "Más o menos", en: "So-so" } },
  { id: "hard", emoji: "😅", name: { es: "Me ha costado", en: "It was hard" } },
];

export function howEmoji(how: How): string {
  return HOWS.find((h) => h.id === how)?.emoji ?? "🙂";
}

/** The mission to show, if there is one. */
export function missionNow(all: Missions): MissionInfo | null {
  return all.missions.find((m) => m.id === all.now) ?? null;
}

/** The places the player doesn't want, after a tap on one of them. */
export function togglePlace(off: Place[], place: Place): Place[] {
  return off.includes(place) ? off.filter((p) => p !== place) : [...off, place];
}

/** The missions of each level, for the list of them all. */
export function missionsByLevel(missions: MissionInfo[]): { level: number; name: Bilingual; missions: MissionInfo[] }[] {
  const levels = [...new Set(missions.map((m) => m.level))].sort((a, b) => a - b);
  return levels.map((level) => ({
    level,
    name: level === 0 ? { es: "Para empezar", en: "To begin with" } : { es: `Con unas ${level} palabras`, en: `With about ${level} words` },
    missions: missions.filter((m) => m.level === level),
  }));
}

/** A day of the diary: "hoy", "ayer", "12 de enero", and the year of another year. */
export function dayOf(unixSeconds: number, now: Date): Bilingual {
  const then = new Date(unixSeconds * 1000);
  const midnight = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  // rounded: a day in which the clocks change is an hour shorter or longer
  const days = Math.round((midnight(now) - midnight(then)) / 86_400_000);
  if (days <= 0) return { es: "hoy", en: "today" };
  if (days === 1) return { es: "ayer", en: "yesterday" };
  const year = then.getFullYear() === now.getFullYear() ? undefined : "numeric";
  const day = (locale: string) => then.toLocaleDateString(locale, { day: "numeric", month: "long", year });
  return { es: day("es-ES"), en: day("en-GB") };
}

// --- learning a piece by heart ----------------------------------------------

/** How much of the text is on the screen: `Piece.leastHelp` counts the same way. */
export type Help = 0 | 1 | 2;

export const HELPS: { id: Help; name: Bilingual; about: Bilingual }[] = [
  {
    id: 0,
    name: { es: "Todo el texto", en: "All the text" },
    about: { es: "Lee cada frase en voz alta.", en: "Read each line aloud." },
  },
  {
    id: 1,
    name: { es: "Pistas", en: "Hints" },
    about: { es: "Solo ves la primera letra de cada palabra.", en: "You only see the first letter of each word." },
  },
  {
    id: 2,
    name: { es: "De memoria", en: "By heart" },
    about: { es: "Di la frase sin mirar. Toca la tarjeta si no te acuerdas.", en: "Say the line without looking. Tap the card if you can't remember." },
  },
];

/**
 * A line with only the first letter of each word: "¡Q__ r___!". The marks
 * around the words stay, because they say how it sounds.
 */
export function hint(text: string): string {
  return text.replace(/(\p{L})([\p{L}\p{M}]*)/gu, (_, first: string, rest: string) => first + "_".repeat([...rest].length));
}

/** What the card of a line shows with so much help. By heart that is nothing, until it is tapped. */
export function shownWith(help: Help, text: string): string {
  return help === 0 ? text : help === 1 ? hint(text) : "· · ·";
}

/** The next step after a rehearsal: less help, if there is any left to take away. */
export function lessHelp(help: Help): Help | null {
  return help === 2 ? null : ((help + 1) as Help);
}

/** What the player has done with a piece. Nothing yet says nothing. */
export function pieceMarks(piece: Piece): { emoji: string; text: Bilingual }[] {
  const marks: { emoji: string; text: Bilingual }[] = [];
  if (piece.performedAt !== null) marks.push({ emoji: "🎤", text: { es: "Ya lo has hecho en público", en: "You've performed it" } });
  if (piece.leastHelp === 2) marks.push({ emoji: "🧠", text: { es: "Te lo sabes de memoria", en: "You know it by heart" } });
  else if (piece.rehearsals > 0) {
    const n = piece.rehearsals;
    marks.push({ emoji: "🔁", text: { es: `Practicado ${n} ${n === 1 ? "vez" : "veces"}`, en: `Practised ${n === 1 ? "once" : `${n} times`}` } });
  }
  return marks;
}

// --- writing one ------------------------------------------------------------

export function emptyLine(): PieceLine {
  return { say: { es: "", en: "" }, act: null };
}

/**
 * The sentences of a pasted text, a line each. Somebody who sends one in a
 * message sends it as a paragraph, so a line that holds several is cut up too.
 */
export function pastedLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .flatMap((line) => line.split(/(?<=[.!?…]["»)]?)\s+(?=["«(¿¡—]*\p{Lu})/u))
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** The lines after pasting `text` into line `at`: that one is replaced, or kept if it had something in it already. */
export function withPasted(lines: PieceLine[], at: number, text: string): PieceLine[] {
  const pasted = pastedLines(text).map((es) => ({ ...emptyLine(), say: { es, en: "" } }));
  const keep = lines[at].say.es.trim() !== "" ? 1 : 0;
  return [...lines.slice(0, at + keep), ...pasted, ...lines.slice(at + 1)];
}
