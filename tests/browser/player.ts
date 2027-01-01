import { expect, type Locator, type Page } from "@playwright/test";
import type { Round, RoundFeedback, RoundResult, SessionKind, SessionStart, SessionSummary } from "../../src/lib/contract.ts";
import { norm } from "../../src/lib/grading.ts";
import { tileKey } from "../../src/lib/keys.ts";
import { LETTERS, marked } from "../../src/lib/letters.ts";
import type { Tilde } from "./server.ts";

export type Kind = Round["type"];
export type By = "mouse" | "touch" | "keys";
type Of<K extends Kind> = Extract<Round, { type: K }>;

/** Where questions of every kind come from. */
const SOURCES: SessionKind[] = ["standard", "articles_phrases", "tricky_words", "speaking", "deep"];

export interface Dealt {
  rounds: Round[];
  /** the answers that Tilde was sent, in order */
  answers: { kind: Kind; result: RoundResult }[];
}

/**
 * Has the next session on this page ask one question of each of these kinds.
 * They are real ones, from as many real sessions as it takes, and their
 * answers go back to those: only the choice of questions is left to chance
 * otherwise, and a test can't wait for luck.
 */
export async function deal(page: Page, tilde: Tilde, kinds: Kind[]): Promise<Dealt> {
  const found = new Map<Kind, { sessionId: number; roundIndex: number; round: Round }>();
  let sessionId = 0;
  // far more often than it ever takes: some kinds are rare
  for (let i = 0; i < 100 && !kinds.every((k) => found.has(k)); i++) {
    const session = await tilde.call<SessionStart>("session_start", { kind: SOURCES[i % SOURCES.length], canRecord: true });
    sessionId ||= session.sessionId;
    session.rounds.forEach((round, roundIndex) => {
      if (!found.has(round.type)) found.set(round.type, { sessionId: session.sessionId, roundIndex, round });
    });
  }
  const chosen = kinds.map((kind) => {
    const one = found.get(kind);
    if (!one) throw new Error(`no ${kind} round in 100 sessions`);
    return one;
  });
  const dealt: Dealt = { rounds: chosen.map(({ round }, id) => ({ ...round, id })), answers: [] };

  await page.route("**/api/session_start", (route) => route.fulfill({ json: { sessionId, kind: "standard", rounds: dealt.rounds } satisfies SessionStart }));
  await page.route("**/api/round_submit", async (route) => {
    const { roundId, result } = route.request().postDataJSON() as { roundId: number; result: RoundResult };
    const real = chosen[roundId];
    dealt.answers.push({ kind: real.round.type, result });
    const args = { sessionId: real.sessionId, roundId: real.round.id, result: { ...result, roundIndex: real.roundIndex } };
    await route.fulfill({ json: await tilde.call<RoundFeedback>("round_submit", args) });
  });
  return dealt;
}

/** How a round is answered: right, or wrong (a card that only shows something is put aside with its other button). */
type Answers = { [K in Kind]: (round: Of<K>, right: boolean) => Promise<void> };

/** The letters that an English keyboard lacks, each with the one it has: "ñ" with "n". */
const PLAIN = new Map([..."naeiouNAEIOU"].map((plain) => [marked(plain)!, plain]));

/** Somebody who plays by mouse, by touch or by keyboard alone. */
export function player(page: Page, by: By) {
  const button = (name: string | RegExp) => page.getByRole("button", { name, exact: typeof name === "string" });
  const press = async (what: Locator) => {
    if (by === "touch") return what.tap();
    if (by === "mouse") return what.click();
    await what.focus();
    await page.keyboard.press("Enter");
  };
  /** Presses a button that has a key of its own. */
  const pressOr = async (key: string, what: Locator) => {
    if (by !== "keys") return press(what);
    await expect(what).toBeEnabled();
    await page.keyboard.press(key);
  };
  const option = (round: { options: string[]; answerIndex: number }, right: boolean) => {
    const i = right ? round.answerIndex : (round.answerIndex + 1) % round.options.length;
    return pressOr(String(i + 1), button(round.options[i]));
  };
  /**
   * Types into the box, which has the focus as the round begins. A Spanish
   * letter comes from its button with a finger, and with the keys as on an
   * English keyboard.
   */
  const type = async (text: string) => {
    const box = page.getByRole("textbox");
    await expect(box).toBeFocused();
    for (const letter of text) {
      if (by === "touch" && LETTERS.some((l) => l === letter)) await button(letter).tap();
      else await page.keyboard.type(by === "keys" && PLAIN.has(letter) ? `${PLAIN.get(letter)}'` : letter);
    }
    await expect(box).toHaveValue(text);
    await pressOr("Enter", button(/^Comprobar/));
  };
  /** With a finger it is "No lo sé", and otherwise nonsense: both are a miss. */
  const miss = () => (by === "touch" ? press(button(/^No lo sé/)) : type("zzz"));
  const next = (right: boolean) => (right ? pressOr("Enter", button(/^¡Lo tengo!/)) : press(button(/^Ya me la sé/)));

  /** Says something to a microphone that is listening. */
  const speakUp = async () => {
    await expect(button(/^Parar/)).toBeVisible();
    // the pretend microphone beeps once a second
    await page.waitForTimeout(1500);
    await pressOr("Space", button(/^Parar/));
  };

  const answers: Answers = {
    new_word: (_, right) => next(right),
    new_phrase: (_, right) => next(right),
    tricky_word: () => next(true),
    choice: option,
    cloze: option,
    listen: option,
    article: (round, right) => option({ options: ["el", "la"], answerIndex: round.article === "el" ? 0 : 1 }, right),
    write: (round, right) => (right ? type(round.answer) : miss()),
    listen_type: (round, right) => (right ? type(round.answer) : miss()),
    conjugation: (round, right) => (right ? type(round.answer) : miss()),
    async match({ pairs }, right) {
      const pick = async (text: string, column: "first" | "last") => {
        // a word can mean itself ("no"): Spanish is on the left
        const tile = button(text)[column]();
        // which key it is, is dealt by chance and printed on it
        await pressOr(by === "keys" ? ((await tile.locator(".key-hint").textContent()) ?? "") : "", tile);
      };
      // two slips: one is forgiven
      if (!right) for (const i of [0, 1]) (await pick(pairs[i].es, "first"), await pick(pairs[i + 1].en, "last"));
      for (const pair of pairs) (await pick(pair.es, "first"), await pick(pair.en, "last"));
    },
    async build(round, right) {
      const left = round.tiles.map((word, id) => ({ id, word }));
      const sentence = norm(round.answer).split(" ");
      // the first word and no more is wrong enough
      for (const word of right ? sentence : sentence.slice(-1)) {
        const at = left.findIndex((tile) => norm(tile.word) === word);
        const [{ id, word: shown }] = left.splice(at, 1);
        // those that are placed come first on the page
        await pressOr(tileKey(id), button(shown).last());
      }
      await pressOr("Enter", button(/^Comprobar/));
    },
    async review_card(_, right) {
      await pressOr("Space", button(/^Revelar significado/));
      await pressOr(right ? "3" : "1", button(right ? /Bien/ : /Otra vez/));
    },
    async speak(_, right) {
      if (!right) return press(button(/^Ahora no puedo hablar/));
      await pressOr("Space", button(/^Grabar/));
      await speakUp();
      await pressOr("Enter", button(/^Seguir/));
    },
  };

  /** Answers the round on the screen. */
  const answer = <K extends Kind>(round: Of<K>, right: boolean) => (answers[round.type] as Answers[K])(round, right);
  /** Goes on after a miss, which waits for the player. */
  const goOn = () => pressOr("Enter", button(/^Seguir/));
  return {
    press,
    button,
    speakUp,
    answer,
    goOn,
    /** Plays a session as it comes, to its end, and misses one in four. `patience`: for the summary, in ms. */
    async playAll(rounds: Round[], patience?: number) {
      for (const [i, round] of rounds.entries()) {
        const box = await page.locator(".round-box > *").elementHandle();
        expect(await flaws(page)).toEqual([]);
        const right = i % 4 < 3 || !asks(round);
        await answer(round, right);
        if (!right) await goOn();
        await box!.waitForElementState("hidden");
      }
      await expect(page.getByRole("heading", { name: "¡Sesión completada!" })).toBeVisible({ timeout: patience });
    },
  };
}

/** What a miss of these is: they have an answer. */
export const asks = (round: Round) => !["new_word", "new_phrase", "tricky_word", "speak"].includes(round.type);

/** The page as it is when it has come to rest: nothing moves, and no confetti falls. */
export async function atRest(page: Page) {
  await page.evaluate(async () => {
    const frame = () => new Promise(requestAnimationFrame);
    const late = performance.now() + 5000;
    do {
      // what has just come up begins to move a moment later
      await frame();
      await frame();
      const moving = document.getAnimations().filter((a) => a.effect?.getComputedTiming().iterations !== Infinity && a.playState === "running");
      if (moving.length === 0 && !document.querySelector("body > canvas")) return;
      await Promise.race([Promise.allSettled(moving.map((a) => a.finished)), new Promise((resolve) => setTimeout(resolve, 2000))]);
    } while (performance.now() < late);
  });
}

/** Asks for all the English there is on the screen, or in the dialog over it: what is behind that can't be tapped. */
export async function showEnglish(page: Page, by: By = "mouse") {
  const dialog = page.getByRole("dialog");
  const on = (await dialog.count()) > 0 ? dialog : page;
  const hidden = on.getByRole("button", { name: "En inglés", pressed: false });
  for (let left = await hidden.count(); left > 0; left--) {
    await (by === "touch" ? hidden.first().tap() : hidden.first().click());
    await expect(hidden).toHaveCount(left - 1);
  }
}

/**
 * What is wrong with this screen at a glance, or with the dialog over it: it
 * scrolls sideways, a control sticks out of the window or lies behind
 * something else, something sticks out of the card or the button it is in, or
 * a text says "undefined". With a finger, also what is too small to be hit.
 */
export async function flaws(page: Page): Promise<string[]> {
  await atRest(page);
  return page.evaluate(() => {
    const wide = document.documentElement.scrollWidth - document.documentElement.clientWidth;
    const on = document.querySelector('[role="dialog"]') ?? document;
    const out = wide > 0 ? [`the page is ${wide} px too wide`] : [];
    for (const control of on.querySelectorAll<HTMLElement>("button, a[href], input, select, textarea")) {
      const { left, right, width, height } = control.getBoundingClientRect();
      if (width === 0 || !control.checkVisibility({ visibilityProperty: true })) continue;
      if (matchMedia("(pointer: coarse)").matches && control.matches("button, a[href]") && getComputedStyle(control).display !== "inline") {
        // `::after` may make what can be hit larger than what is seen
        const around = getComputedStyle(control, "::after");
        const more = (...sides: ("top" | "bottom" | "left" | "right")[]) =>
          around.content === "none" ? 0 : sides.reduce((sum, side) => sum + Math.max(0, -parseFloat(around[side]) || 0), 0);
        const size = [width + more("left", "right"), height + more("top", "bottom")];
        // seven letters side by side on the smallest phone leave 37 px for each
        if (size[0] < 36 || size[1] < 43) out.push(`"${control.textContent?.trim().slice(0, 40)}" is only ${size.map(Math.round).join(" by ")} px`);
      }
      if (left < -1 || right > innerWidth + 1) out.push(`"${control.textContent?.trim().slice(0, 40)}" is at ${Math.round(left)} to ${Math.round(right)} of ${innerWidth} px`);
    }
    for (const box of document.querySelectorAll<HTMLElement>("main .card, main button, main a[href]")) {
      const { left, right } = box.getBoundingClientRect();
      for (const inside of box.querySelectorAll<HTMLElement>("*")) {
        const at = inside.getBoundingClientRect();
        if (at.width === 0 || (at.left >= left - 2 && at.right <= right + 2)) continue;
        out.push(`"${inside.textContent?.trim().slice(0, 40)}" is at ${Math.round(at.left)} to ${Math.round(at.right)} px, in a box from ${Math.round(left)} to ${Math.round(right)}`);
      }
    }
    out.push(...(document.body.innerText.match(/.*(\[object |\b(undefined|null|NaN)\b).*/g) ?? []));

    const scrolled = [...document.querySelectorAll("*")].filter((e) => e.scrollHeight > e.clientHeight).map((e) => [e, e.scrollTop] as const);
    for (const control of on.querySelectorAll<HTMLElement>("button, a[href], input, select, textarea")) {
      // the dark around a dialog, which closes it
      if (control.tabIndex === -1 && control.getAttribute("aria-label") === "Cerrar") continue;
      if (!control.checkVisibility({ visibilityProperty: true }) || getComputedStyle(control).pointerEvents === "none") continue;
      control.scrollIntoView({ block: "center", behavior: "instant" });
      const { left, top, width, height } = control.getBoundingClientRect();
      const there = document.elementFromPoint(left + width / 2, top + height / 2);
      // a link over two lines has its parent in the middle
      if (width === 0 || !there || there.contains(control) || control.contains(there)) continue;
      out.push(`"${control.textContent?.trim().slice(0, 40)}" is behind "${there.textContent?.trim().slice(0, 40)}"`);
    }
    for (const [element, top] of scrolled) element.scrollTop = top;
    return out;
  });
}

export type { SessionSummary };
