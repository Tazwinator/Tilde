import { api } from "./api";
import { createClipPlayer, type Clip } from "./clipPlayer";

// One element for every clip. An iPhone lets a page make sound by itself only
// on an element that a tap has loaded or started before: with one of its own,
// the second voice of a row would stay silent.
let element: HTMLAudioElement | null = null;
// Goes up with every clip, so that stopping an old one leaves alone what the
// element plays now.
let latest = 0;

function start(base64: string, ended: (heard: boolean) => void): Clip | null {
  try {
    const el = (element ??= new Audio());
    const mine = ++latest;
    el.onended = () => ended(true);
    el.src = `data:audio/wav;base64,${base64}`;
    void el.play().catch((e: unknown) => {
      ended(false);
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

/**
 * For a tap that leads to sound later on, by itself: see `element`. Whatever
 * was playing stops.
 */
export function readyAudio(): void {
  stopAudio();
  try {
    (element ??= new Audio()).load();
  } catch {
    /* audio device unavailable */
  }
}

const player = createClipPlayer({ tts: (text) => api.ttsAudio(text), start });

/**
 * Play round audio: prefer the provided base64 wav (data: URL),
 * otherwise fall back to backend TTS. Whatever was playing stops first.
 */
export function playRoundAudio(base64: string | null, fallbackText?: string): void {
  player.play(base64, fallbackText);
}

/** Plays wavs one after another; `onNow` hears which, and null once it is quiet again. */
export function playInTurn(clips: readonly string[], onNow: (index: number | null) => void): void {
  player.playRow(clips, onNow);
}

/** Stops round audio, and keeps speech that is still on its way from starting. */
export function stopAudio(): void {
  player.stop();
}
