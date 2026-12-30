/**
 * Which round clip may sound (see audio.ts). One at a time, and none that
 * arrives late. No runtime imports, so `node --test` can load it.
 */

export interface Clip {
  stop(): void;
}

export interface ClipPlayerDeps {
  /** Speech for a text as a base64 wav, or null with no speech engine. */
  tts(text: string): Promise<string | null>;
  /**
   * Starts a clip; null when it can't be played. `ended` is called when it is
   * over, with false if it was never heard: the browser wouldn't play it.
   */
  start(base64: string, ended: (heard: boolean) => void): Clip | null;
}

export function createClipPlayer(deps: ClipPlayerDeps) {
  // A new clip or stop() replaces it, so replaying with Space can't stack
  // the same word on top of itself.
  let current: Clip | null = null;
  // Goes up with every play and stop. Speech still being made when the
  // player has moved on finds a newer number and stays silent.
  let generation = 0;
  // who is told which clip of a row is playing
  let watching: ((index: number | null) => void) | null = null;

  function stop(): void {
    generation += 1;
    current?.stop();
    current = null;
    const watcher = watching;
    watching = null;
    watcher?.(null);
  }

  /**
   * Plays clips one after another. `onNow` hears which one is playing, and
   * null once none is: the last is over, something else plays, or stop().
   */
  function playRow(clips: readonly string[], onNow: (index: number | null) => void): void {
    stop();
    const mine = generation;
    watching = onNow;
    const from = (index: number) => {
      if (index === clips.length) {
        stop();
        return;
      }
      onNow(index);
      current = deps.start(clips[index], (heard) => {
        if (mine !== generation) return;
        if (heard) from(index + 1);
        else stop();
      });
      if (!current) stop();
    };
    from(0);
  }

  /** Plays the given wav, or else asks for speech of `fallbackText`. */
  function play(base64: string | null, fallbackText?: string): void {
    stop();
    if (base64) {
      current = deps.start(base64, () => {});
      return;
    }
    if (!fallbackText) return;
    const mine = generation;
    void deps.tts(fallbackText).then((b64) => {
      if (b64 && mine === generation) current = deps.start(b64, () => {});
    });
  }

  return { play, playRow, stop };
}
