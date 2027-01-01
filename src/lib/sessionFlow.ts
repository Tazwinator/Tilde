/**
 * One session from start to summary, with no framework in it. The page hands
 * in a view object (a `$state` proxy, so what is written here shows on
 * screen) and every side effect; `node --test` drives the same code with a
 * fake clock. Play and the sidecar both run on it.
 *
 * It must stay loadable by `node --test` as it is: no runtime imports but of
 * files that can be loaded too, by their full names, and only TypeScript that
 * can be stripped (no enums, no parameter properties).
 */
import { describe, LOST_ANSWERS, SESSION_GONE } from "./errors.ts";
import type { Outbox } from "./outbox";
import type { Badge, Pace, Round, RoundFeedback, RoundResult, SessionKind, SessionStart, SessionSummary, UndoReason } from "./contract";

/** The kinds the play page can run. */
export type PlayKind = "quick" | "standard" | "deep" | "review_only" | "articles_phrases" | "tricky_words" | "speaking" | "adults";

const LENGTHS: readonly string[] = ["quick", "standard", "deep"];

function isPlayKind(kind: string | null | undefined): kind is PlayKind {
  return kind != null && [...LENGTHS, "review_only", "articles_phrases", "tricky_words", "speaking", "adults"].includes(kind);
}

/**
 * The session a visit to /play starts: what the URL asks for when that is a
 * kind the page can run, else the saved "sesión por defecto", else Normal.
 * Neither value is checked anywhere before it gets here.
 */
export function resolveKind(requested: string | null, saved: string | null | undefined): PlayKind {
  if (isPlayKind(requested)) return requested;
  if (saved != null && LENGTHS.includes(saved)) return saved as PlayKind;
  return "standard";
}

/** The lists joined in order, each badge once. */
export function mergeBadges(...lists: Badge[][]): Badge[] {
  const seen = new Set<string>();
  const merged: Badge[] = [];
  for (const list of lists) {
    for (const badge of list) {
      if (seen.has(badge.id)) continue;
      seen.add(badge.id);
      merged.push(badge);
    }
  }
  return merged;
}

/**
 * How long a round answered right stays up before the next one appears (a
 * miss stays until the player goes on). An intro card, a self-graded card and
 * a sentence said aloud have nothing to reveal.
 */
export const PLAY_REVEAL_MS: Record<Round["type"], number> = {
  new_word: 0,
  new_phrase: 0,
  tricky_word: 0,
  review_card: 0,
  speak: 0,
  choice: 700,
  cloze: 700,
  article: 1200, // "la mano" is said as the answer is given
  listen: 700,
  match: 600,
  build: 900,
  write: 1200, // so is the word
  conjugation: 900,
  listen_type: 900,
};

/** Time to hear the word or phrase a choice round says once it is answered. */
/** A slower voice takes longer to say it. */
export const SPOKEN_ANSWER_REVEAL_MS: Record<Pace, number> = { normal: 1200, slow: 1700, slower: 2400 };

/**
 * The reveal on the play page. A choice that asks for the Spanish word says
 * it as the answer is given, as an article and a written word are said, and
 * the next round's audio would cut it short.
 */
export function playRevealMs(round: Round, pace: Pace): number {
  const says = round.type === "article" || round.type === "write" || (round.type === "choice" && round.promptLang !== "es");
  if (says) return SPOKEN_ANSWER_REVEAL_MS[pace];
  return PLAY_REVEAL_MS[round.type];
}

export const SIDECAR_REVEAL_MS = 650;

/**
 * The `quality` an intro card sends for "Ya me la sé": round_submit then
 * saves the word or phrase as known instead of starting to teach it (see
 * RoundResult.quality). "¡Lo tengo!" sends none.
 */
export const KNOWN_ALREADY = 4;

/** How long a pill stays up. */
const FLASH_MS = 900;

/**
 * True when an answer has just taken the combo to a multiple of five, which
 * is when the page throws confetti. An intro card is not an answer, and it
 * comes back with the combo as it was (so does a round sent twice): a combo
 * that merely still stands at five has had its confetti.
 */
export function comboMilestone(before: number, after: number): boolean {
  return after > before && after % 5 === 0;
}

/** What a round says about an answer besides right or wrong. */
export interface AnswerDetails {
  /** a review card's grade; on an intro card, KNOWN_ALREADY for "Ya me la sé" */
  quality?: number;
  /** match rounds: the words that were paired wrong */
  missedWordIds?: number[];
  /** what was answered, as text */
  given?: string;
  /** dictation: whether the word being practised was written (null: can't tell) */
  wordCorrect?: boolean | null;
  /** it was right, but there is something to read: stay up until continue() */
  hold?: boolean;
  /** "No lo sé": a miss with nothing given */
  dontKnow?: boolean;
}

export type OnAnswered = (correct: boolean, details?: AnswerDetails) => void;

/** Praise for a right answer. A miss has none: its round stays up instead. */
export interface Flash {
  text: string;
  /** goes up with every pill, so the page can replay its animation */
  seq: number;
}

export interface FlowView {
  /**
   * `saving`: all is answered, and not all of it has arrived. It goes on to
   * `done` by itself. `error`: the session couldn't start, or, if there is a
   * `session`, it isn't open any more.
   */
  phase: "loading" | "playing" | "saving" | "empty" | "done" | "error";
  kind: SessionKind | null;
  definitionLang: string;
  /** how fast Tilde speaks */
  pace: Pace;
  session: SessionStart | null;
  idx: number;
  xp: number;
  combo: number;
  flash: Flash | null;
  summary: SessionSummary | null;
  /** badges earned by an answer, kept for the summary (see mergeBadges) */
  roundBadges: Badge[];
  /** how each answered round went, by its index: the progress dots */
  results: ("right" | "miss" | "undone" | "skipped")[];
  /** an answer is in and the next round isn't on screen yet */
  answering: boolean;
  /** the answered round stays up until continue() */
  held: boolean;
  /** whether the miss on screen can be taken back, or has been */
  undo: "none" | "offered" | "done";
  /** an undo, or the reason for one, is on its way: nothing else goes until it is there */
  undoing: boolean;
  /** what the player said had happened, once it is saved */
  reason: UndoReason | null;
  /** the miss on screen is a "No lo sé" */
  dontKnow: boolean;
  /** answers that will never be saved: the session was gone before they arrived */
  lost: number;
}

export function initialView(): FlowView {
  return {
    phase: "loading",
    kind: null,
    definitionLang: "en",
    pace: "normal",
    session: null,
    idx: 0,
    xp: 0,
    combo: 0,
    flash: null,
    summary: null,
    roundBadges: [],
    results: [],
    answering: false,
    held: false,
    undo: "none",
    undoing: false,
    reason: null,
    dontKnow: false,
    lost: 0,
  };
}

export interface FlowDeps {
  api: {
    /** Left out by a page that shows no definitions and has a fixed kind. */
    getSettings?(): Promise<{ definitionLang: string; sessionLength: string; speechPace: Pace }>;
    startSession(kind: SessionKind): Promise<SessionStart>;
    /** Closes a session that nobody has played. What has been played goes to the outbox. */
    finishSession(sessionId: number): Promise<SessionSummary>;
  };
  /** Takes what is answered to Tilde, however often it has to try. */
  outbox: Pick<Outbox, "answer" | "undo" | "finish">;
  clock: {
    setTimeout(fn: () => void, ms: number): unknown;
    clearTimeout(id: unknown): void;
    now(): number;
  };
  /** Announces badges on whatever screen is showing; the one call that still happens after leaving. */
  celebrate(badges: Badge[]): void;
  reportError(e: unknown): void;
  /** The pill's text for a right answer. Left out by a page that shows no pill. */
  flashText?(fb: RoundFeedback): string;
  /** `comboBefore` is the combo as it stood before this answer (see comboMilestone). */
  onFeedback?(fb: RoundFeedback, comboBefore: number): void;
  onDone?(summary: SessionSummary): void;
  revealMs(round: Round): number;
}

export interface FlowOptions {
  /** `?kind=` as it came from the URL */
  requested: string | null;
  /** overrides `requested` and the saved default (the sidecar) */
  fixedKind?: SessionKind;
}

export interface Flow {
  start(): Promise<void>;
  /**
   * A round reports its answer the moment it is given. A miss keeps the round
   * up until continue(), however small: one pair of a match round is enough.
   */
  answer(correct: boolean, details?: AnswerDetails): Promise<void>;
  continue(): void;
  /**
   * The player can't do this kind of round now ("Ahora no puedo hablar"). It
   * goes by without an answer, and the ones of its kind that were still to
   * come are left out.
   */
  skip(): void;
  /** Tilde speaks at another pace now: what the rounds still have to say is said at that one. */
  setPace(pace: Pace): void;
  /**
   * "No ha sido culpa mía": the miss on screen no longer counts. The round
   * still stays up until continue(). Called again with a reason, it saves
   * what the player says happened.
   */
  undo(reason?: UndoReason): Promise<void>;
  /** While paused (the exit dialog is open) neither the next round nor the summary appears. */
  setPaused(paused: boolean): void;
  /**
   * Finishes the session and announces its badges; the caller then navigates
   * away. It doesn't wait for a connection that is gone: what hasn't arrived
   * is sent when it can be.
   */
  exit(): Promise<void>;
  /** The page is going away: go quiet now, finish the session in the background. Safe to call twice. */
  leave(): void;
}

/** How a session ends on the screen. */
type End = { phase: "saving" } | { phase: "done"; summary: SessionSummary } | { phase: "error" };

// an api call that throws instead of returning a promise is still just a failed call
function attempt<T>(call: () => Promise<T>): Promise<T> {
  try {
    return call();
  } catch (e) {
    return Promise.reject(e);
  }
}

export function createFlow(view: FlowView, deps: FlowDeps, opts: FlowOptions): Flow {
  const { api, clock, outbox } = deps;

  let session: SessionStart | null = null;
  let started = false;
  // Set by leave() and exit(). From then on nothing here writes to the view,
  // starts a timer or calls back into the page: it may already be gone.
  let left = false;
  // the session has been finished, or is gone: nothing more is asked of it
  let finished = false;
  let paused = false;
  let advancePending = false;
  // how the session ended while paused: it goes on screen when that is over
  let ending: End | null = null;
  let advanceTimer: unknown = null;
  let flashTimer: unknown = null;
  let flashSeq = 0;
  let roundStart = 0;
  // a right answer, for the pill once its round makes way for the next
  let praised: RoundFeedback | null = null;

  // sounds and confetti are extras: one that throws must not strand the session
  function extra(fn: () => void): void {
    try {
      fn();
    } catch (e) {
      deps.reportError(e);
    }
  }

  function celebrate(badges: Badge[]): void {
    if (badges.length > 0) extra(() => deps.celebrate(badges));
  }

  async function start(): Promise<void> {
    if (started || left) return;
    started = true;

    const known: SessionKind | null = opts.fixedKind ?? (isPlayKind(opts.requested) ? opts.requested : null);
    const getSettings = api.getSettings;
    const settingsCall = getSettings ? attempt(() => getSettings()) : Promise.resolve(null);
    // a kind that doesn't hang on the settings starts alongside them
    const earlyCall = known ? attempt(() => api.startSession(known)) : Promise.resolve(null);
    // settled together: neither can fail unobserved, and a session that did
    // start is still known when the other call failed
    const [settings, early] = await Promise.allSettled([settingsCall, earlyCall]);

    let failure: { reason: unknown } | null = null;
    if (settings.status === "rejected") failure = { reason: settings.reason };
    else if (early.status === "rejected") failure = { reason: early.reason };

    let kind = known;
    let s = early.status === "fulfilled" ? early.value : null;
    if (!failure && !left && !kind) {
      const saved = settings.status === "fulfilled" ? settings.value?.sessionLength : null;
      kind = resolveKind(opts.requested, saved);
      const chosen = kind;
      try {
        s = await attempt(() => api.startSession(chosen));
      } catch (e) {
        failure = { reason: e };
      }
    }

    if (left || failure || !s) {
      // nobody will play this session: don't leave it open in the backend
      if (s) {
        const id = s.sessionId;
        void attempt(() => api.finishSession(id)).catch(() => {});
      }
      if (!left) {
        // no session is a failure too, or "Preparando la mesa…" would stay for ever
        deps.reportError(failure ? failure.reason : new Error("Tilde no ha preparado la sesión."));
        view.phase = "error";
      }
      return;
    }

    session = s;
    view.kind = kind;
    if (settings.status === "fulfilled" && settings.value) {
      view.definitionLang = settings.value.definitionLang;
      view.pace = settings.value.speechPace;
    }
    view.session = s;
    if (s.rounds.length === 0) {
      view.phase = "empty";
      // Nothing to play, so it is closed now and not when the page goes: an
      // empty session must not sit open in the backend for as long as this
      // screen is up. `finished` first, so that leaving doesn't send it again.
      finished = true;
      const id = s.sessionId;
      void attempt(() => api.finishSession(id)).catch(() => {});
      return;
    }
    roundStart = clock.now();
    view.phase = "playing";
  }

  async function answer(correct: boolean, details: AnswerDetails = {}): Promise<void> {
    if (left || finished || !session || view.phase !== "playing" || view.answering || view.held) return;
    const round = session.rounds[view.idx];
    if (!round) return;
    view.answering = true;
    view.results[view.idx] = correct ? "right" : "miss";
    const missedWordIds = details.missedWordIds ?? [];
    const missed = !correct || missedWordIds.length > 0;
    const t0 = clock.now();
    const sessionId = session.sessionId;
    const result: RoundResult = {
      roundIndex: view.idx,
      correct,
      // the time to answer, without the reveal that follows
      durationMs: Math.max(0, Math.round(t0 - roundStart)),
      quality: details.quality ?? null,
      missedWordIds,
      given: details.given ?? null,
      wordCorrect: details.wordCorrect ?? null,
    };

    let feedback: RoundFeedback | null = null;
    let late = false;
    // Sent at once, whatever happens next: an answer given is always graded,
    // also when the player leaves during the reveal.
    const sent = outbox.answer(sessionId, round.id, result);
    const heard = sent.done.then((fb) => {
      feedback = fb;
      score(fb, late);
    }, lostAnswer);
    // Without a connection the game goes on, and the score follows when
    // there is one again.
    await Promise.race([heard, sent.delayed]);
    late = true;
    if (left || finished) return;
    // with no feedback there is nothing to praise it with yet
    praised = correct ? feedback : null;

    // The right answer takes a while to read, and to see what went wrong.
    if (missed || details.hold) {
      view.undo = missed ? "offered" : "none";
      view.dontKnow = details.dontKnow ?? false;
      view.held = true;
      return;
    }
    // a slow submit eats into the reveal instead of adding to it
    const wait = deps.revealMs(round) - (clock.now() - t0);
    if (wait > 0) advanceTimer = clock.setTimeout(advance, wait);
    else advance();
  }

  /** What an answer has brought. The party is only for one that is still on screen. */
  function score(fb: RoundFeedback, late: boolean): void {
    celebrate(fb.newBadges);
    if (left) return;
    const comboBefore = view.combo;
    view.xp += fb.xpGained;
    view.combo = fb.combo;
    view.roundBadges = mergeBadges(view.roundBadges, fb.newBadges);
    const onFeedback = deps.onFeedback;
    if (onFeedback && !late) extra(() => onFeedback(fb, comboBefore));
  }

  function lostAnswer(e: unknown): void {
    view.lost += 1;
    // told once, however many it was
    if (left && view.lost === 1) deps.reportError(LOST_ANSWERS);
    refused(e);
  }

  /** Tilde doesn't want it, and never will. */
  function refused(e: unknown): void {
    if (left) return;
    if (describe(e) !== SESSION_GONE) deps.reportError(e);
    // (a finish on its way hears the same, and ends it)
    else if (!finished) {
      finished = true;
      end({ phase: "error" });
    }
  }

  function advance(): void {
    advanceTimer = null;
    if (left || finished || !session) return;
    if (paused) {
      advancePending = true;
      return;
    }
    advancePending = false;
    showFlash();
    if (view.idx + 1 >= session.rounds.length) {
      finish();
      return;
    }
    view.idx += 1;
    roundStart = clock.now();
    view.answering = false;
  }

  function showFlash(): void {
    const fb = praised;
    praised = null;
    const flashText = deps.flashText;
    if (!fb || !flashText) return;
    let text = "";
    extra(() => {
      text = flashText(fb);
    });
    if (text === "") return;
    // each pill gets its own full time: the one before must not take it down early
    if (flashTimer !== null) clock.clearTimeout(flashTimer);
    const seq = ++flashSeq;
    view.flash = { text, seq };
    flashTimer = clock.setTimeout(() => {
      flashTimer = null;
      if (view.flash && view.flash.seq === seq) view.flash = null;
    }, FLASH_MS);
  }

  function skip(): void {
    if (left || finished || !session || view.phase !== "playing" || view.answering || view.held) return;
    const { type } = session.rounds[view.idx];
    // the backend knows a round by its id: those that move up are still found
    session = { ...session, rounds: session.rounds.filter((round, i) => i <= view.idx || round.type !== type) };
    view.session = session;
    view.results[view.idx] = "skipped";
    view.answering = true;
    advance();
  }

  function setPace(pace: Pace): void {
    if (left || !session) return;
    view.pace = pace;
    // The audio that came with the rounds is at the pace the session was made
    // with. A round without any asks for it when it wants to be heard.
    const rounds = session.rounds.map((round) => ("audioBase64" in round ? { ...round, audioBase64: null } : round));
    session = { ...session, rounds };
    view.session = session;
  }

  function resume(): void {
    // an undo on its way must get there before the next answer does
    if (left || !view.held || view.undoing) return;
    view.held = false;
    view.undo = "none";
    view.reason = null;
    advance();
  }

  async function undo(reason?: UndoReason): Promise<void> {
    if (left || finished || !session || !view.held || view.undoing) return;
    // first the undo, then one reason for it
    if (view.undo === "none" || (view.undo === "done" && (!reason || view.reason))) return;
    const round = session.rounds[view.idx];
    if (!round) return;
    const sessionId = session.sessionId;
    view.undoing = true;
    let taken = true;
    const sent = outbox.undo(sessionId, round.id, reason ?? null);
    const heard = sent.done.then(
      (fb) => {
        if (!left) view.combo = fb.combo;
      },
      (e) => {
        taken = false;
        refused(e);
      },
    );
    await Promise.race([heard, sent.delayed]);
    if (left || finished) return;
    view.undoing = false;
    // too late for it: the button is still there, and so is the way on
    if (!taken) return;
    view.undo = "done";
    view.reason = reason ?? null;
    // a match round with one slip was right, and is right still
    if (view.results[view.idx] === "miss") view.results[view.idx] = "undone";
  }

  function setPaused(value: boolean): void {
    paused = value;
    if (paused) return;
    if (ending) {
      const late = ending;
      ending = null;
      end(late);
    } else if (advancePending) advance();
  }

  function finish(): void {
    if (finished || !session) return;
    finished = true;
    const sent = outbox.finish(session.sessionId);
    let over = false;
    void sent.done.then(
      (summary) => {
        over = true;
        // the summary screen that would have shown them is gone
        if (left) celebrate(summary.newBadges);
        else end({ phase: "done", summary });
      },
      () => {
        over = true;
        if (!left) end({ phase: "error" });
      },
    );
    void sent.delayed.then(() => {
      if (!over && !left) end({ phase: "saving" });
    });
  }

  /** The last round makes way for what comes after it. */
  function end(how: End): void {
    // the exit dialog is open: the screen must not change under it
    if (paused) {
      ending = how;
      return;
    }
    view.phase = how.phase;
    if (how.phase !== "done") return;
    view.summary = how.summary;
    const onDone = deps.onDone;
    if (onDone) extra(() => onDone(how.summary));
  }

  function goQuiet(): void {
    left = true;
    if (advanceTimer !== null) clock.clearTimeout(advanceTimer);
    if (flashTimer !== null) clock.clearTimeout(flashTimer);
    advanceTimer = null;
    flashTimer = null;
    // A summary still waiting behind the exit dialog will never be shown:
    // its badges go to the toasts, as after any finish nobody sees.
    const unseen = ending;
    ending = null;
    if (unseen?.phase === "done") celebrate(unseen.summary.newBadges);
  }

  async function exit(): Promise<void> {
    goQuiet();
    if (!session || finished) return;
    finished = true;
    const sent = outbox.finish(session.sessionId);
    // it fails if the session is gone: then there is nothing left to finish
    const heard = sent.done.then((summary) => celebrate(summary.newBadges), () => {});
    await Promise.race([heard, sent.delayed]);
  }

  function leave(): void {
    if (!left) void exit();
  }

  return { start, answer, continue: resume, skip, setPace, undo, setPaused, exit, leave };
}
