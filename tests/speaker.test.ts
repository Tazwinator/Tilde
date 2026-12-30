// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";

/** An iPhone's audio elements: each one is silent until a tap has loaded or started it. */
const phone = { tapping: false, elements: [] };
globalThis.Audio = class {
  paused = true;
  src = "";
  loads = 0;
  #unlocked = false;
  constructor() {
    phone.elements.push(this);
  }
  load() {
    this.loads += 1;
    this.paused = true;
    if (phone.tapping) this.#unlocked = true;
  }
  play() {
    if (phone.tapping) this.#unlocked = true;
    if (!this.#unlocked) return Promise.reject(new DOMException("no tap", "NotAllowedError"));
    this.paused = false;
    return Promise.resolve();
  }
  pause() {
    this.paused = true;
  }
};
const tap = (what) => {
  phone.tapping = true;
  what();
  phone.tapping = false;
};
const { startClip, unlockSpeaker } = await import("../src/lib/speaker.ts");
const { createClipPlayer } = await import("../src/lib/clipPlayer.ts");

test("after one tap anywhere, every clip starts by itself on an iPhone", async () => {
  const ends = [];
  startClip("cero", (heard) => ends.push(heard));
  const [el] = phone.elements;
  assert.equal(el.paused, true, "nobody has tapped yet, and that is no error");
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(ends, [false], "whoever waits for the end is told that nothing was heard");

  tap(unlockSpeaker);
  assert.equal(el.paused, true, "the tap itself makes no sound");
  for (const clip of ["uno", "dos", "tres"]) {
    startClip(clip);
    assert.equal(el.paused, false, clip);
    assert.equal(el.src, `data:audio/wav;base64,${clip}`);
  }
  assert.equal(phone.elements.length, 1, "a second element would need a tap of its own");
});

test("the first tap doesn't cut off a clip that is playing already", () => {
  const [el] = phone.elements;
  startClip("uno");
  const { loads } = el;
  tap(unlockSpeaker);
  assert.deepEqual([el.paused, el.loads], [false, loads]);
});

test("stopping a clip leaves alone the one that took its place", () => {
  const [el] = phone.elements;
  const uno = startClip("uno");
  const dos = startClip("dos");
  uno.stop();
  assert.equal(el.paused, false);
  dos.stop();
  assert.equal(el.paused, true);
});

test("two voices in turn need no tap between them", () => {
  const [el] = phone.elements;
  const player = createClipPlayer({ tts: async () => null, start: startClip });
  const playing = [];
  player.playRow(["tilde", "yo"], (i) => playing.push(i));
  assert.match(el.src, /tilde$/);
  el.onended();
  assert.match(el.src, /yo$/);
  assert.equal(el.paused, false);
  el.onended();
  assert.deepEqual(playing, [0, 1, null]);
  assert.equal(phone.elements.length, 1);
});
