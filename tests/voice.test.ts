// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// Made-up recordings: a tone stands in for speech, with silence or hiss round it.
import { test } from "node:test";
import assert from "node:assert/strict";
import { asLoudAs, bars, fromBase64, loudness, RATE, toBase64, trimmed, wav } from "../src/lib/voice.ts";

/** Pieces of [seconds, loudness], one after another. */
function sound(...pieces) {
  const samples = pieces.flatMap(([seconds, level]) =>
    Array.from({ length: Math.round(seconds * RATE) }, (_, i) => level * Math.sin((2 * Math.PI * 200 * i) / RATE)),
  );
  return Float32Array.from(samples);
}
const seconds = (samples) => samples.length / RATE;
const near = (a, b, by) => assert.ok(Math.abs(a - b) <= by, `${a} is not within ${by} of ${b}`);

test("the silence before and after a recording goes, and a margin stays", () => {
  const cut = trimmed(sound([1.5, 0.002], [1, 0.3], [0.5, 0], [1, 0.3], [2, 0.002]));
  // both words, the pause between them, and 0.15 s at each end
  near(seconds(cut), 2.8, 0.05);
});

test("a soft end belongs to the word", () => {
  near(seconds(trimmed(sound([1, 0.001], [0.5, 0.3], [0.3, 0.04], [1, 0.001]))), 1.1, 0.05);
});

test("speech right up to the edges is kept whole", () => {
  const all = sound([1, 0.3]);
  assert.equal(trimmed(all).length, all.length);
});

test("a recording with nobody in it is nothing, and a quiet voice is something", () => {
  assert.equal(trimmed(sound([2, 0])), null);
  assert.equal(trimmed(sound([2, 0.002])), null);
  assert.equal(trimmed(new Float32Array(0)), null);
  near(seconds(trimmed(sound([1, 0.0003], [1, 0.01], [1, 0.0003]))), 1.3, 0.05);
});

test("loudness is that of the speech, whatever the pauses", () => {
  near(loudness(sound([1, 0.3])), 0.3 / Math.SQRT2, 0.005);
  near(loudness(sound([1, 0.3], [3, 0], [1, 0.3])), 0.3 / Math.SQRT2, 0.005);
  assert.equal(loudness(new Float32Array(0)), 0);
});

test("a recording is made as loud as the voice it is compared with", () => {
  const target = loudness(sound([1, 0.4]));
  for (const level of [0.05, 0.4, 0.9]) near(loudness(asLoudAs(sound([1, level]), target)), target, 0.005);
});

test("but never so loud that it distorts, nor silence into noise", () => {
  // one loud knock over quiet speech
  const knock = asLoudAs(sound([1, 0.05], [0.02, 0.9], [1, 0.05]), 0.6);
  assert.ok(Math.max(...knock) <= 0.981);
  assert.ok(Math.max(...asLoudAs(sound([1, 0.004]), 0.3)) <= 0.081);
  const silence = new Float32Array(100);
  assert.deepEqual(asLoudAs(silence, 0.3), silence);
});

test("the drawing shows where the sound is", () => {
  const drawn = bars(sound([1, 0.4], [1, 0], [1, 0.2], [1, 0]), 4);
  near(drawn[0], 1, 0.001);
  assert.equal(drawn[1], 0);
  near(drawn[2], 0.5, 0.01);
  assert.equal(drawn[3], 0);
  assert.deepEqual(bars(new Float32Array(10), 3), [0, 0, 0]);
});

test("a wav file says what it holds, and survives base64", () => {
  const samples = Float32Array.of(0, 0.5, -1, 1, 2);
  const file = wav(samples);
  assert.equal(file.length, 44 + 10);
  const view = new DataView(file.buffer);
  assert.equal(new TextDecoder().decode(file.subarray(0, 4)), "RIFF");
  assert.equal(new TextDecoder().decode(file.subarray(8, 16)), "WAVEfmt ");
  assert.equal(view.getUint32(24, true), RATE);
  assert.equal(view.getUint32(40, true), 10);
  // what is over the top is cut, not turned round into its opposite
  assert.deepEqual([0, 1, 2, 3, 4].map((i) => view.getInt16(44 + i * 2, true)), [0, 16384, -32767, 32767, 32767]);
  assert.deepEqual(fromBase64(toBase64(file)), file);
  // longer than a function call takes arguments
  const long = wav(new Float32Array(200_000));
  assert.equal(fromBase64(toBase64(long)).length, long.length);
});
