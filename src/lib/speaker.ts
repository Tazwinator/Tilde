/**
 * Starts spoken clips, all of them on one audio element. An iPhone lets a
 * page make sound by itself only on an element that a tap has loaded or
 * started before, and a round speaks as it appears, with no tap: on an
 * element of its own it would stay silent. No runtime imports, so
 * `node --test` can load it.
 */
import type { Clip } from "./clipPlayer";

let element: HTMLAudioElement | null = null;
// Goes up with every clip, so that stopping an old one leaves alone what the
// element plays now.
let latest = 0;

/**
 * Plays a base64 wav in place of whatever is playing; null when it can't be.
 * `done` hears whether it was played to its end, and nothing once the clip
 * has been replaced by another.
 */
export function startClip(base64: string, done?: (heard: boolean) => void): Clip | null {
  try {
    const el = (element ??= new Audio());
    const mine = ++latest;
    const over = (heard: boolean) => {
      if (mine === latest) done?.(heard);
    };
    el.onended = () => over(true);
    el.src = `data:audio/wav;base64,${base64}`;
    void el.play().catch((e: unknown) => {
      over(false);
      // AbortError: pausing a clip before it has started, or starting
      // another, rejects its play(), and that was us. NotAllowedError: a
      // browser makes no sound on a page nobody has touched yet, such as a
      // session just reloaded. The round's 🔊 plays it.
      const expected = e instanceof DOMException && ["AbortError", "NotAllowedError"].includes(e.name);
      if (!expected) throw e;
    });
    return {
      stop: () => {
        if (mine === latest) el.pause();
      },
    };
  } catch {
    /* audio device unavailable */
    return null;
  }
}

/** For the first tap, wherever it lands: from then on clips may start by
 * themselves on an iPhone too. It makes no sound, and leaves alone a clip
 * that is playing already, which needed no tap. */
export function unlockSpeaker(): void {
  try {
    const el = (element ??= new Audio());
    if (el.paused) el.load();
  } catch {
    /* audio device unavailable */
  }
}
