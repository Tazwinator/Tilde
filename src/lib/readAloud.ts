/**
 * Reads a text aloud, sentence by sentence, from wherever it was stopped.
 * No runtime imports, so `node --test` can load it.
 */
import type { Clip } from "./clipPlayer";

export interface ReadAloudDeps {
  /** Speech for a text as a base64 wav, or null with no speech engine. */
  tts(text: string): Promise<string | null>;
  /** Starts a clip. `done(true)` once it has been heard, `done(false)` if it can't be. */
  start(base64: string, done: (heard: boolean) => void): Clip | null;
  /** The breath between two sentences. */
  pause(): Promise<void>;
  /** Which sentence is being read, or null for none. */
  onChange(sentence: number | null): void;
}

export function createReadAloud(texts: string[], deps: ReadAloudDeps) {
  let clip: Clip | null = null;
  /** what is being read, and whether that is all */
  let reading: { i: number; alone: boolean } | null = null;
  /** where "Escuchar" goes on */
  let next = 0;
  // Goes up with every start and stop: what was asked for before that, a
  // clip still being made or a pause, finds a newer number and does nothing.
  let turn = 0;
  // The sentence after the one being read is asked for already, so that the
  // reading doesn't wait for the voice at every full stop.
  const made = new Map<number, Promise<string | null>>();

  function speech(i: number): Promise<string | null> {
    let promise = made.get(i);
    if (!promise) {
      promise = deps.tts(texts[i]);
      made.set(i, promise);
      // one that failed is asked for again the next time
      promise.then((wav) => wav ?? made.delete(i), () => made.delete(i));
    }
    return promise;
  }

  function stop(): void {
    turn += 1;
    clip?.stop();
    clip = null;
    reading = null;
    deps.onChange(null);
  }

  /** Reads sentence `i`, and those after it unless it is to be `alone`. */
  async function read(i: number, alone: boolean): Promise<void> {
    stop();
    const mine = turn;
    reading = { i, alone };
    deps.onChange(i);
    let wav: string | null;
    try {
      wav = await speech(i);
    } catch (e) {
      if (mine === turn) stop();
      throw e;
    }
    if (mine !== turn) return;
    if (!wav) return stop();
    if (!alone && i + 1 < texts.length) void speech(i + 1).catch(() => {});
    clip = deps.start(wav, (heard) => {
      if (mine !== turn) return;
      if (!heard || alone) return stop();
      if (i + 1 >= texts.length) {
        next = 0;
        return stop();
      }
      next = i + 1;
      void deps.pause().then(() => (mine === turn ? read(i + 1, false) : undefined));
    });
    if (!clip) stop();
  }

  return {
    /** Goes on from where it was stopped, or starts at the beginning. */
    play: () => read(next, false),
    /** Reads one sentence. "Escuchar" goes on from there afterwards. */
    one(i: number) {
      next = i;
      return read(i, true);
    },
    stop,
    /** Tilde speaks at another pace now: what was made is asked for again,
     * and the sentence that is being read starts over. */
    async renew(): Promise<void> {
      made.clear();
      if (reading) await read(reading.i, reading.alone);
    },
  };
}
