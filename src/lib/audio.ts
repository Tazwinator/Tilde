import { api } from "./api";
import { createClipPlayer } from "./clipPlayer";
import { startClip } from "./speaker";

const player = createClipPlayer({ tts: (text) => api.ttsAudio(text), start: startClip });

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
