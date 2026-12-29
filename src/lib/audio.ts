import { api } from "./api";
import { createClipPlayer, type Clip } from "./clipPlayer";

function start(base64: string): Clip | null {
  try {
    const el = new Audio(`data:audio/wav;base64,${base64}`);
    void el.play().catch((e: unknown) => {
      // AbortError: pausing a clip before it has started rejects its play(),
      // and that was us. NotAllowedError: a browser makes no sound on a page
      // nobody has touched yet, such as a session just reloaded. The round's
      // 🔊 plays it.
      const expected = e instanceof DOMException && ["AbortError", "NotAllowedError"].includes(e.name);
      if (!expected) throw e;
    });
    return { stop: () => el.pause() };
  } catch {
    /* audio device unavailable */
    return null;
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

/** Stops round audio, and keeps speech that is still on its way from starting. */
export function stopAudio(): void {
  player.stop();
}
