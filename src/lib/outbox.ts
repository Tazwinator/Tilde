/**
 * What the player has answered, on its way to Tilde. An answer that doesn't
 * arrive is not lost: it waits here and is sent again, in its turn, until
 * Tilde has it. There is one of these for the whole app, so it goes on while
 * the player plays, and after they have left the session.
 *
 * Sending twice does no harm. Tilde knows an answer, an undo and a finish it
 * has had already, and says the same again (crates/tilde-app, round_submit).
 *
 * Nothing of the framework in it, as in sessionFlow.ts: `node --test` drives
 * it with a fake clock.
 */
import type { RoundFeedback, RoundResult, SessionSummary, UndoReason } from "./contract";
import { CANNOT_UNDO, describe, SESSION_GONE, TILDE_IS_SLOW } from "./errors.ts";

/** What is kept for the next time Tilde is opened. */
export type Kept =
  | { kind: "answer"; sessionId: number; roundId: number; result: RoundResult }
  | { kind: "undo"; sessionId: number; roundId: number; reason: UndoReason | null };

/** Keeps what hasn't arrived where a closed page doesn't take it along. */
export interface Store {
  read(): Kept[];
  /** All that waits of that session, in order. */
  write(sessionId: number, waiting: Kept[]): void;
}

export interface OutboxDeps {
  api: {
    submitRound(sessionId: number, roundId: number, result: RoundResult): Promise<RoundFeedback>;
    undoRound(sessionId: number, roundId: number, reason: UndoReason | null): Promise<RoundFeedback>;
    finishSession(sessionId: number): Promise<SessionSummary>;
  };
  clock: {
    setTimeout(fn: () => void, ms: number): unknown;
    clearTimeout(id: unknown): void;
  };
  store: Store;
  /** For the screen: how many answers wait, and what keeps them (null: nothing does). */
  onChange?(answers: number, trouble: string | null): void;
}

export interface Sending<T> {
  /** Tilde's answer, however long it takes. Fails only when there is no point in trying again. */
  done: Promise<T>;
  /** It isn't going to be quick: sending has failed, or is taking long. For who can't wait. */
  delayed: Promise<void>;
}

export interface Outbox {
  answer(sessionId: number, roundId: number, result: RoundResult): Sending<RoundFeedback>;
  undo(sessionId: number, roundId: number, reason: UndoReason | null): Sending<RoundFeedback>;
  /** Goes after all the answers of that session. */
  finish(sessionId: number): Sending<SessionSummary>;
  /** Tries now, and not when the pause is over. */
  retry(): void;
  /**
   * Sends what was still waiting when Tilde was last closed. True when some
   * of it was answered in a session that is gone, and so is lost.
   */
  sendLeftovers(): Promise<boolean>;
}

/** How long sending may take before nobody waits for it any longer. */
export const PATIENCE_MS = 5000;
/** The pauses before trying again; the last one from then on. */
export const PAUSES_MS = [1000, 2000, 4000, 8000, 15000];

interface Item {
  kept: Kept | null;
  sessionId: number;
  send(): Promise<unknown>;
  resolve(answer: never): void;
  reject(e: unknown): void;
}

/** True when trying again can't help: what it was for isn't there any more. */
export function isFinal(e: unknown): boolean {
  const message = describe(e);
  return message === SESSION_GONE || message === CANNOT_UNDO;
}

export function createOutbox({ api, clock, store, onChange }: OutboxDeps): Outbox {
  const queue: Item[] = [];
  let sending = false;
  let trouble: string | null = null;
  let failures = 0;
  let pause: unknown = null;
  /** those who can't wait for what is being sent */
  let impatient: (() => void)[] = [];

  function tell(): void {
    const answered = new Set(queue.flatMap(({ kept }) => (kept ? [`${kept.sessionId} ${kept.roundId}`] : [])));
    onChange?.(answered.size, trouble);
  }

  function keep(sessionId: number): void {
    store.write(
      sessionId,
      queue.flatMap(({ kept }) => (kept?.sessionId === sessionId ? [kept] : [])),
    );
  }

  function troubled(what: string): void {
    trouble = what;
    const waiting = impatient;
    impatient = [];
    for (const go of waiting) go();
    tell();
  }

  function take(item: Item): void {
    queue.splice(queue.indexOf(item), 1);
    if (item.kept) keep(item.sessionId);
  }

  function request(item: Kept): Promise<RoundFeedback> {
    return item.kind === "answer"
      ? api.submitRound(item.sessionId, item.roundId, item.result)
      : api.undoRound(item.sessionId, item.roundId, item.reason);
  }

  function push<T>(sessionId: number, kept: Kept | null, send: () => Promise<T>): Sending<T> {
    const delayed = trouble === null ? new Promise<void>((go) => impatient.push(go)) : Promise.resolve();
    const done = new Promise<T>((resolve, reject) => {
      queue.push({ kept, sessionId, send, resolve, reject });
    });
    if (kept) keep(sessionId);
    void work();
    return { done, delayed };
  }

  // One at a time and in order, or an undo could overtake its answer. What
  // can't be sent holds up the rest of its own session, and no other.
  async function work(): Promise<void> {
    if (sending) return;
    sending = true;
    if (pause !== null) clock.clearTimeout(pause);
    pause = null;
    const heldUp = new Set<number>();
    for (;;) {
      const item = queue.find(({ sessionId }) => !heldUp.has(sessionId));
      if (!item) break;
      const slow = clock.setTimeout(() => troubled(TILDE_IS_SLOW), PATIENCE_MS);
      try {
        // (a call that throws instead of returning a promise is a failed call too)
        const answer = await item.send();
        clock.clearTimeout(slow);
        take(item);
        item.resolve(answer as never);
      } catch (e) {
        clock.clearTimeout(slow);
        if (!isFinal(e)) {
          heldUp.add(item.sessionId);
          troubled(describe(e));
          continue;
        }
        // with its session gone, all that was to follow has nowhere to go either
        const lost = describe(e) === SESSION_GONE ? queue.filter(({ sessionId }) => sessionId === item.sessionId) : [item];
        for (const each of lost) {
          take(each);
          each.reject(e);
        }
      }
      if (heldUp.size === 0) {
        trouble = null;
        failures = 0;
        tell();
      }
    }
    sending = false;
    if (queue.length > 0) {
      pause = clock.setTimeout(() => void work(), PAUSES_MS[Math.min(failures, PAUSES_MS.length - 1)]);
      failures += 1;
    } else {
      impatient = [];
    }
  }

  const sendKept = (kept: Kept) => push(kept.sessionId, kept, () => request(kept));

  return {
    answer: (sessionId, roundId, result) => sendKept({ kind: "answer", sessionId, roundId, result }),
    undo: (sessionId, roundId, reason) => sendKept({ kind: "undo", sessionId, roundId, reason }),
    finish: (sessionId) => push(sessionId, null, () => api.finishSession(sessionId)),
    retry() {
      failures = 0;
      void work();
    },
    async sendLeftovers() {
      const results = await Promise.allSettled(store.read().map((kept) => sendKept(kept).done));
      return results.some((r) => r.status === "rejected" && describe(r.reason) === SESSION_GONE);
    },
  };
}

const PREFIX = "tilde-unsent-";

/**
 * Keeps it in the browser's own storage, a session to a key: two tabs then
 * don't write over each other's. Without a storage (it is full, or switched
 * off) what waits is still sent for as long as the page is open.
 */
export function browserStore(storage: () => Storage): Store {
  return {
    read() {
      try {
        const box = storage();
        const keys = Array.from({ length: box.length }, (_, i) => box.key(i) ?? "").filter((key) => key.startsWith(PREFIX));
        return keys.sort().flatMap((key) => {
          try {
            return JSON.parse(box.getItem(key) ?? "[]") as Kept[];
          } catch {
            box.removeItem(key);
            return [];
          }
        });
      } catch {
        return [];
      }
    },
    write(sessionId, waiting) {
      try {
        if (waiting.length > 0) storage().setItem(PREFIX + sessionId, JSON.stringify(waiting));
        else storage().removeItem(PREFIX + sessionId);
      } catch {
        // see above
      }
    },
  };
}
