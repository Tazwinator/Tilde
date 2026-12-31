// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import { test } from "node:test";
import assert from "node:assert/strict";
import { createReadAloud } from "../src/lib/readAloud.ts";

const settle = () => new Promise((resolve) => setImmediate(resolve));

function setup(texts = ["uno", "dos", "tres"], { tts } = {}) {
  const t = { asked: [], started: [], at: null, stopped: 0, done: null, breathe: null };
  t.reader = createReadAloud(texts, {
    tts: (text) => {
      t.asked.push(text);
      return tts ? tts(text) : Promise.resolve(`wav:${text}`);
    },
    start(base64, done) {
      t.started.push(base64);
      t.done = done;
      return { stop: () => t.stopped++ };
    },
    pause: () => new Promise((resolve) => (t.breathe = resolve)),
    onChange: (n) => (t.at = n),
  });
  /** the clip that is playing ends, and the breath after it */
  t.next = async () => {
    t.done(true);
    await settle();
    t.breathe?.();
    await settle();
  };
  return t;
}

test("reads to the end, sentence by sentence, and starts over the next time", async () => {
  const t = setup();
  t.reader.play();
  await settle();
  assert.equal(t.at, 0);
  // the next one is being made while this one is heard
  assert.deepEqual(t.asked, ["uno", "dos"]);
  await t.next();
  assert.equal(t.at, 1);
  await t.next();
  assert.equal(t.at, 2);
  await t.next();
  assert.equal(t.at, null);
  assert.deepEqual(t.started, ["wav:uno", "wav:dos", "wav:tres"]);
  t.reader.play();
  await settle();
  assert.equal(t.at, 0);
  // and no sentence is made twice
  assert.deepEqual(t.asked, ["uno", "dos", "tres"]);
});

test("goes on from the sentence where it was stopped", async () => {
  const t = setup();
  t.reader.play();
  await settle();
  await t.next();
  t.reader.stop();
  assert.equal(t.at, null);
  t.reader.play();
  await settle();
  assert.equal(t.at, 1);
});

test("a stop in the breath between two sentences holds", async () => {
  const t = setup();
  t.reader.play();
  await settle();
  t.done(true);
  t.reader.stop();
  t.breathe();
  await settle();
  assert.equal(t.at, null);
  assert.deepEqual(t.started, ["wav:uno"]);
});

test("a clip that is made after the stop stays silent", async () => {
  let make;
  const t = setup(["uno"], { tts: () => new Promise((resolve) => (make = resolve)) });
  t.reader.play();
  t.reader.stop();
  make("wav");
  await settle();
  assert.deepEqual(t.started, []);
  assert.equal(t.at, null);
});

test("one sentence is read alone, and the reading goes on from there", async () => {
  const t = setup();
  t.reader.one(1);
  await settle();
  assert.equal(t.at, 1);
  t.done(true);
  await settle();
  assert.equal(t.at, null);
  assert.deepEqual(t.started, ["wav:dos"]);
  t.reader.play();
  await settle();
  assert.equal(t.at, 1);
});

test("at a new pace all is made again, and the sentence that is read starts over", async () => {
  let pace = "fast";
  const t = setup(undefined, { tts: (text) => Promise.resolve(`${pace}:${text}`) });
  t.reader.play();
  await settle();
  await t.next();
  pace = "slow";
  t.reader.renew();
  await settle();
  assert.equal(t.at, 1);
  await t.next();
  assert.deepEqual(t.started, ["fast:uno", "fast:dos", "slow:dos", "slow:tres"]);
});

test("a new pace doesn't make it read on, nor start to read", async () => {
  const t = setup();
  t.reader.renew();
  await settle();
  assert.deepEqual([t.at, t.asked], [null, []]);
  // one sentence that is read alone stays alone
  t.reader.one(1);
  await settle();
  t.reader.renew();
  await settle();
  t.done(true);
  await settle();
  assert.deepEqual([t.at, t.started], [null, ["wav:dos", "wav:dos"]]);
});

test("a sound that the browser refuses stops the reading there", async () => {
  const t = setup();
  t.reader.play();
  await settle();
  t.done(false);
  await settle();
  assert.equal(t.at, null);
  t.reader.play();
  await settle();
  assert.equal(t.at, 0);
});

test("without a voice, and when the voice fails, nothing is left hanging", async () => {
  const silent = setup(["uno"], { tts: () => Promise.resolve(null) });
  await silent.reader.play();
  assert.equal(silent.at, null);

  let fails = true;
  const t = setup(["uno"], { tts: (text) => (fails ? Promise.reject(new Error("no")) : Promise.resolve(text)) });
  await assert.rejects(t.reader.play());
  assert.equal(t.at, null);
  // asked for again the next time
  fails = false;
  t.reader.play();
  await settle();
  assert.equal(t.at, 0);
});

test("a late end of a stopped clip is not taken for the end of the new one", async () => {
  const t = setup();
  t.reader.play();
  await settle();
  const old = t.done;
  t.reader.one(2);
  await settle();
  old(false);
  await settle();
  assert.equal(t.at, 2);
});
