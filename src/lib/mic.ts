import { inBrowser } from "./api";
import type { Take } from "./recorder";
import { asLoudAs, fromBase64, loudness, RATE, toBase64, trimmed, wav } from "./voice";

/**
 * Whether this page can record at all. Browsers give a microphone only to a
 * page that came over HTTPS (or from this very machine). The desktop app is
 * left out: the web view it uses on Linux has none, and nobody has tried the
 * others.
 */
export const canRecord: boolean =
  inBrowser &&
  typeof navigator !== "undefined" &&
  typeof navigator.mediaDevices?.getUserMedia === "function" &&
  typeof MediaRecorder !== "undefined";

/**
 * Whether a session may count on the microphone: not once the player has told
 * the browser no. A browser that can't say is taken to agree.
 */
export async function micWelcome(): Promise<boolean> {
  if (!canRecord) return false;
  try {
    const { state } = await navigator.permissions.query({ name: "microphone" as PermissionName });
    return state !== "denied";
  } catch {
    return true;
  }
}

/**
 * Opens the microphone, and settles when it is recording: what is said before
 * that is lost, so nothing should tell the player to speak yet.
 *
 * No echo cancelling: nothing plays meanwhile, and on a phone it can turn a
 * recording into a telephone call.
 */
export async function openMic(): Promise<Take> {
  const stream = await navigator.mediaDevices.getUserMedia({
    audio: { channelCount: 1, echoCancellation: false, noiseSuppression: true, autoGainControl: true },
  });
  const release = () => stream.getTracks().forEach((track) => track.stop());
  try {
    const recorder = new MediaRecorder(stream);
    const parts: Blob[] = [];
    recorder.ondataavailable = (e) => parts.push(e.data);
    const ended = new Promise<void>((resolve) => (recorder.onstop = () => resolve()));
    await new Promise<void>((resolve, reject) => {
      recorder.onstart = () => resolve();
      recorder.onerror = (e) => reject((e as Event & { error?: unknown }).error ?? e);
      recorder.start();
    });
    return {
      ended,
      async stop() {
        if (recorder.state !== "inactive") recorder.stop();
        await ended;
        release();
        return new Blob(parts, { type: recorder.mimeType });
      },
      cancel() {
        if (recorder.state !== "inactive") recorder.stop();
        release();
      },
    };
  } catch (e) {
    release();
    throw e;
  }
}

/** The sound in a file of any kind the browser can play. */
async function decode(file: ArrayBuffer): Promise<Float32Array> {
  // this kind of context makes no sound, so it needs nobody's leave
  const sound = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(file);
  return sound.getChannelData(0);
}

/** A sound that can be played and drawn. */
export interface Clip {
  base64: string;
  samples: Float32Array;
}

/**
 * Tilde's voice, as it comes from the server. Its samples leave out the
 * silence around it, as a recording's do: the two are drawn side by side, and
 * a longer row should mean that it took longer to say.
 */
export async function readVoice(base64: string): Promise<Clip> {
  const samples = await decode(fromBase64(base64).buffer);
  return { base64, samples: trimmed(samples) ?? samples };
}

/** A recording, without its silence and as loud as Tilde's voice; null if there is nothing in it. */
export async function readRecording(blob: Blob, voice: Clip | null): Promise<Clip | null> {
  const speech = trimmed(await decode(await blob.arrayBuffer()));
  if (!speech) return null;
  const samples = asLoudAs(speech, voice ? loudness(voice.samples) : 0.1);
  return { base64: toBase64(wav(samples)), samples };
}
