// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// The recorder with a pretend microphone that the test opens and unplugs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createRecorder, initialRecorderView, LONGEST_MS, micProblem } from "../src/lib/recorder.ts";

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}
const settle = () => new Promise((resolve) => setImmediate(resolve));
const named = (name) => Object.assign(new Error(name), { name });

function setup() {
  const opened = [];
  const read = [];
  const heard = [];
  const timers = new Map();
  let nextTimer = 0;
  let on = 0;
  const view = initialRecorderView();
  const recorder = createRecorder(view, {
    open() {
      const d = deferred();
      opened.push(d);
      return d.promise;
    },
    read(blob) {
      const d = deferred();
      read.push({ blob, ...d });
      return d.promise;
    },
    onOwn: (own) => heard.push(own),
    clock: {
      setTimeout: (fn, ms) => (timers.set(++nextTimer, { fn, ms }), nextTimer),
      clearTimeout: (id) => timers.delete(id),
    },
  });
  /** A microphone that is on until it is let go of. */
  const mic = (name) => {
    const ended = deferred();
    let live = true;
    on += 1;
    const off = () => {
      if (live) on -= 1;
      live = false;
    };
    return {
      ended: ended.promise,
      unplug: () => ended.resolve(),
      async stop() {
        off();
        ended.resolve();
        return name;
      },
      cancel() {
        off();
        ended.resolve();
      },
    };
  };
  return { recorder, view, opened, read, heard, timers, mic, micsOn: () => on };
}

/** Starts a recording and lets the browser say yes. */
async function recording(t, name = "take") {
  void t.recorder.start();
  const mic = t.mic(name);
  t.opened.at(-1).resolve(mic);
  await settle();
  assert.equal(t.view.state, "recording");
  return mic;
}

test("from the first tap to the sound of it", async () => {
  const t = setup();
  void t.recorder.start();
  // nobody is told to speak before the microphone is on
  assert.equal(t.view.state, "asking");
  t.opened[0].resolve(t.mic("uno"));
  await settle();
  assert.equal(t.view.state, "recording");
  void t.recorder.stop();
  assert.equal(t.view.state, "working");
  await settle();
  assert.equal(t.micsOn(), 0);
  assert.equal(t.read[0].blob, "uno");
  t.read[0].resolve("sound of uno");
  await settle();
  assert.deepEqual({ ...t.view }, { state: "idle", own: "sound of uno", problem: null });
  assert.deepEqual(t.heard, ["sound of uno"]);
  assert.equal(t.timers.size, 0);
});

test("two taps are one recording, and a stop without one does nothing", async () => {
  const t = setup();
  await t.recorder.stop();
  void t.recorder.start();
  void t.recorder.start();
  assert.equal(t.opened.length, 1);
  t.opened[0].resolve(t.mic("uno"));
  await settle();
  void t.recorder.start();
  void t.recorder.stop();
  void t.recorder.stop();
  await settle();
  assert.deepEqual([t.opened.length, t.read.length], [1, 1]);
});

test("why there is no microphone", async () => {
  for (const [error, problem] of [
    [named("NotAllowedError"), "denied"],
    [named("NotFoundError"), "missing"],
    [named("NotReadableError"), "busy"],
    [named("InvalidStateError"), "failed"],
    [null, "failed"],
  ]) {
    assert.equal(micProblem(error), problem);
    const t = setup();
    void t.recorder.start();
    t.opened[0].reject(error);
    await settle();
    assert.deepEqual([t.view.state, t.view.problem], ["idle", problem]);
    // and it can be tried again, which clears what was said
    void t.recorder.start();
    assert.deepEqual([t.view.state, t.view.problem], ["asking", null]);
  }
});

test("a try that didn't work leaves the recording before it", async () => {
  const t = setup();
  await recording(t);
  void t.recorder.stop();
  await settle();
  t.read[0].resolve("the good one");
  await settle();

  await recording(t);
  void t.recorder.stop();
  await settle();
  t.read[1].resolve(null);
  await settle();
  assert.deepEqual({ ...t.view }, { state: "idle", own: "the good one", problem: "silent" });

  await recording(t);
  void t.recorder.stop();
  await settle();
  t.read[2].reject(named("EncodingError"));
  await settle();
  assert.deepEqual({ ...t.view }, { state: "idle", own: "the good one", problem: "failed" });
  assert.deepEqual(t.heard, ["the good one"]);
});

test("the microphone is let go of when the player leaves while the browser asks", async () => {
  const t = setup();
  void t.recorder.start();
  t.recorder.cancel();
  assert.equal(t.view.state, "idle");
  t.opened[0].resolve(t.mic("late"));
  await settle();
  assert.equal(t.micsOn(), 0);
  assert.equal(t.view.state, "idle");
  // the same with a no that comes too late: it is nobody's problem any more
  void t.recorder.start();
  t.recorder.cancel();
  t.opened[1].reject(named("NotAllowedError"));
  await settle();
  assert.equal(t.view.problem, null);
});

test("and when they leave in the middle of a recording, or while it is made ready", async () => {
  const t = setup();
  await recording(t);
  t.recorder.cancel();
  await settle();
  assert.deepEqual([t.micsOn(), t.read.length, t.timers.size], [0, 0, 0]);

  await recording(t);
  void t.recorder.stop();
  await settle();
  t.recorder.cancel();
  t.read[0].resolve("too late");
  await settle();
  assert.deepEqual([t.view.state, t.view.own, t.heard.length], ["idle", null, 0]);
});

test("a recording that is cancelled doesn't end the next one", async () => {
  const t = setup();
  await recording(t);
  t.recorder.cancel();
  void t.recorder.start();
  t.opened[1].resolve(t.mic("dos"));
  await settle();
  await settle();
  assert.equal(t.view.state, "recording");
  assert.equal(t.micsOn(), 1);
});

test("one that nobody stops ends by itself, and so does one whose microphone goes", async () => {
  const t = setup();
  await recording(t, "forgotten");
  const [timer] = t.timers.values();
  assert.equal(timer.ms, LONGEST_MS);
  timer.fn();
  await settle();
  assert.deepEqual([t.read[0].blob, t.micsOn()], ["forgotten", 0]);
  t.read[0].resolve("uno");
  await settle();

  const mic = await recording(t, "unplugged");
  mic.unplug();
  await settle();
  assert.deepEqual([t.view.state, t.read[1].blob, t.micsOn()], ["working", "unplugged", 0]);
});
