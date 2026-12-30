/**
 * One recording after another, from the tap that starts it to the sound of
 * it: what may happen when, and that the microphone never stays on. No
 * runtime imports: `node --test` drives it with a pretend microphone, and
 * mic.ts has the real one.
 */

/** A recording that is being made. */
export interface Take {
  /** Ends it, lets go of the microphone, and gives what was recorded. */
  stop(): Promise<Blob>;
  /** Lets go of the microphone; what was recorded is dropped. */
  cancel(): void;
  /** Settles if it ends by itself: the microphone was unplugged, or taken away. */
  ended: Promise<void>;
}

/**
 * Why there is no recording: the browser or the player said no, there is no
 * microphone, another program has it, nothing could be heard, or anything
 * else.
 */
export type MicProblem = "denied" | "missing" | "busy" | "silent" | "failed";

export interface RecorderView<T> {
  /** "asking": the browser may be asking the player for the microphone.
   * "working": it is recorded, and being made ready to play. */
  state: "idle" | "asking" | "recording" | "working";
  /** the last recording that worked, until there is another */
  own: T | null;
  /** what went wrong with the last try */
  problem: MicProblem | null;
}

export interface RecorderDeps<T> {
  /** Opens the microphone; settles once it is really recording. */
  open(): Promise<Take>;
  /** Makes a recording ready to play; null when there is nothing to hear in it. */
  read(blob: Blob): Promise<T | null>;
  /** There is a new recording. */
  onOwn(own: T): void;
  clock: {
    setTimeout(fn: () => void, ms: number): unknown;
    clearTimeout(id: unknown): void;
  };
}

export interface Recorder {
  start(): Promise<void>;
  stop(): Promise<void>;
  /** Drops the recording being made. The one before it stays. */
  cancel(): void;
}

/** A recording nobody stops ends here. The longest sentence takes a beginner
 * less than half of it. */
export const LONGEST_MS = 30_000;

export function initialRecorderView<T>(): RecorderView<T> {
  return { state: "idle", own: null, problem: null };
}

/** What an error of getUserMedia or MediaRecorder means, by its name. */
export function micProblem(e: unknown): MicProblem {
  switch ((e as { name?: unknown } | null)?.name) {
    case "NotAllowedError":
    case "SecurityError":
      return "denied";
    case "NotFoundError":
    case "OverconstrainedError":
      return "missing";
    case "NotReadableError":
    case "AbortError":
      return "busy";
    default:
      return "failed";
  }
}

export function createRecorder<T>(view: RecorderView<T>, deps: RecorderDeps<T>): Recorder {
  let take: Take | null = null;
  let timer: unknown = null;
  // Goes up with every start and cancel. Whatever comes back from the
  // microphone afterwards belongs to a try that is over.
  let current = 0;

  function noTimer(): void {
    if (timer !== null) deps.clock.clearTimeout(timer);
    timer = null;
  }

  async function start(): Promise<void> {
    if (view.state !== "idle") return;
    const mine = ++current;
    view.state = "asking";
    view.problem = null;
    let opened: Take;
    try {
      opened = await deps.open();
    } catch (e) {
      if (mine !== current) return;
      view.state = "idle";
      view.problem = micProblem(e);
      return;
    }
    // the player left, or changed their mind, while the browser was asking
    if (mine !== current) {
      opened.cancel();
      return;
    }
    take = opened;
    view.state = "recording";
    timer = deps.clock.setTimeout(() => void stop(), LONGEST_MS);
    void opened.ended.then(() => {
      if (mine === current) void stop();
    });
  }

  async function stop(): Promise<void> {
    if (view.state !== "recording" || !take) return;
    const mine = current;
    const ending = take;
    take = null;
    noTimer();
    view.state = "working";
    let own: T | null = null;
    let problem: MicProblem = "silent";
    try {
      own = await deps.read(await ending.stop());
    } catch {
      problem = "failed";
    }
    if (mine !== current) return;
    view.state = "idle";
    if (own === null) {
      view.problem = problem;
      return;
    }
    view.own = own;
    deps.onOwn(own);
  }

  function cancel(): void {
    current += 1;
    noTimer();
    take?.cancel();
    take = null;
    view.state = "idle";
  }

  return { start, stop, cancel };
}
