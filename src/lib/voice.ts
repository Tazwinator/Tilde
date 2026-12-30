/**
 * What is done to a recording so that it can be held against Tilde's voice:
 * the silence round it goes, and it is made as loud. No runtime imports, so
 * `node --test` can load it as it is.
 *
 * Sound is mono, as samples from -1 to 1.
 */

/** Samples a second: about what Tilde's voice has, and plenty for speech. */
export const RATE = 24_000;

/** Speech is looked at this many seconds at a time. */
const FRAME_S = 0.02;

/** A recording that never gets louder than this has nobody in it: a microphone
 * that is muted, or not the one that was spoken into. */
const NOTHING = 0.003;

/** What is this much quieter than the loudest moment is not speech. */
const QUIET = 0.06;

/** How much is left before the first sound and after the last, in seconds:
 * an "s" begins and ends softly. */
const MARGIN_S = 0.15;

/** The most a recording is made louder. More would be mostly noise. */
const MOST_GAIN = 20;

/** How loud each frame is (the root of the mean square). */
function frames(samples: Float32Array, rate: number): number[] {
  const size = Math.max(1, Math.round(rate * FRAME_S));
  const loud: number[] = [];
  for (let at = 0; at < samples.length; at += size) {
    const frame = samples.subarray(at, at + size);
    let sum = 0;
    for (const s of frame) sum += s * s;
    loud.push(Math.sqrt(sum / frame.length));
  }
  return loud;
}

const highest = (values: Iterable<number>): number => {
  let max = 0;
  for (const v of values) max = Math.max(max, Math.abs(v));
  return max;
};

/** The recording without the silence before and after; null if there is nothing in it. */
export function trimmed(samples: Float32Array, rate = RATE): Float32Array | null {
  const loud = frames(samples, rate);
  const most = highest(loud);
  if (most < NOTHING) return null;
  const speech = (l: number) => l >= most * QUIET;
  const size = Math.max(1, Math.round(rate * FRAME_S));
  const margin = Math.round(rate * MARGIN_S);
  const from = loud.findIndex(speech) * size - margin;
  const to = (loud.findLastIndex(speech) + 1) * size + margin;
  return samples.slice(Math.max(0, from), Math.min(samples.length, to));
}

/** How loud the speech in it is, whatever pauses it has. */
export function loudness(samples: Float32Array, rate = RATE): number {
  const loud = frames(samples, rate);
  const most = highest(loud);
  const speech = loud.filter((l) => l > 0 && l >= most * QUIET);
  if (speech.length === 0) return 0;
  return Math.sqrt(speech.reduce((sum, l) => sum + l * l, 0) / speech.length);
}

/** The same sound, as loud as `target` (see loudness) as far as that goes without distorting. */
export function asLoudAs(samples: Float32Array, target: number, rate = RATE): Float32Array {
  const own = loudness(samples, rate);
  if (own === 0 || target === 0) return samples;
  const gain = Math.min(target / own, MOST_GAIN, 0.98 / highest(samples));
  return samples.map((s) => s * gain);
}

/**
 * A drawing of the sound in `n` bars, from 0 to 1 (its loudest). Two sounds
 * drawn with as many bars a second can be compared at a glance: where the
 * words are, and who took longer.
 */
export function bars(samples: Float32Array, n: number): number[] {
  const most = highest(samples);
  return Array.from({ length: n }, (_, i) => {
    const part = samples.subarray(Math.floor((i * samples.length) / n), Math.floor(((i + 1) * samples.length) / n));
    return most === 0 ? 0 : highest(part) / most;
  });
}

/** The samples as a wav file: 16 bits, mono. */
export function wav(samples: Float32Array, rate = RATE): Uint8Array {
  const out = new DataView(new ArrayBuffer(44 + samples.length * 2));
  const text = (at: number, s: string) => {
    for (let i = 0; i < s.length; i++) out.setUint8(at + i, s.charCodeAt(i));
  };
  text(0, "RIFF");
  out.setUint32(4, 36 + samples.length * 2, true);
  text(8, "WAVEfmt ");
  out.setUint32(16, 16, true);
  out.setUint16(20, 1, true); // not compressed
  out.setUint16(22, 1, true); // one channel
  out.setUint32(24, rate, true);
  out.setUint32(28, rate * 2, true);
  out.setUint16(32, 2, true);
  out.setUint16(34, 16, true);
  text(36, "data");
  out.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => out.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, s)) * 32767), true));
  return new Uint8Array(out.buffer);
}

export function toBase64(bytes: Uint8Array): string {
  let text = "";
  // in pieces: a call takes only so many arguments
  for (let at = 0; at < bytes.length; at += 0x8000) text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  return btoa(text);
}

export function fromBase64(base64: string): Uint8Array<ArrayBuffer> {
  return Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
}
