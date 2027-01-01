// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// What is answered, on its way to a Tilde that may not be there. How a session
// behaves meanwhile is in sessionFlow.test.ts.
import { test } from "node:test";
import assert from "node:assert/strict";
import { browserStore, createOutbox, PATIENCE_MS, PAUSES_MS } from "../src/lib/outbox.ts";
import { CANNOT_UNDO, SESSION_GONE, TILDE_IS_SLOW, UNREACHABLE } from "../src/lib/errors.ts";

/** Lets every promise callback that is ready run. */
const settle = () => new Promise((resolve) => setImmediate(resolve));

/** As much of `localStorage` as is used. */
function fakeStorage() {
  const items = new Map();
  return {
    get length() {
      return items.size;
    },
    key: (i) => [...items.keys()][i] ?? null,
    getItem: (key) => items.get(key) ?? null,
    setItem: (key, value) => void items.set(key, String(value)),
    removeItem: (key) => void items.delete(key),
  };
}

/**
 * An outbox and a Tilde that answers as `says` tells it to: a value, or an
 * Error or a string to fail with; `undefined` never answers.
 */
function setup(storage = fakeStorage()) {
  const timers = [];
  const calls = [];
  const shown = [];
  const t = { says: () => "ok", storage, timers, calls, shown };
  const call =
    (name) =>
    async (...args) => {
      calls.push([name, ...args]);
      const answer = t.says(name, ...args);
      if (answer === undefined) return new Promise(() => {});
      if (answer instanceof Error || answer === SESSION_GONE || answer === CANNOT_UNDO || answer === DISK_FULL) throw answer;
      return answer;
    };
  t.outbox = createOutbox({
    api: { submitRound: call("submit"), undoRound: call("undo"), finishSession: call("finish") },
    clock: {
      setTimeout(fn, ms) {
        const timer = { fn, ms };
        timers.push(timer);
        return timer;
      },
      clearTimeout: (timer) => void (timers.includes(timer) && timers.splice(timers.indexOf(timer), 1)),
    },
    store: browserStore(() => storage),
    onChange: (answers, trouble) => shown.push([answers, trouble]),
  });
  /** the one timer there is, which must be for `ms`, goes off */
  t.after = async (ms) => {
    assert.deepEqual(timers.map((timer) => timer.ms), [ms]);
    timers.pop().fn();
    await settle();
  };
  return t;
}

const DISK_FULL = "No queda espacio en el disco; no se pudo guardar tu progreso.";
const down = () => new Error(UNREACHABLE);
const result = (given) => ({ roundIndex: 0, correct: true, durationMs: 1, quality: null, missedWordIds: [], given, wordCorrect: null });

test("what arrives leaves nothing behind", async () => {
  const t = setup();
  const sent = t.outbox.answer(7, 100, result("casa"));
  assert.equal(t.storage.length, 1, "kept before it is known to have arrived");
  assert.equal(await sent.done, "ok");
  await settle();
  assert.equal(t.storage.length, 0);
  assert.deepEqual(t.timers, []);
  assert.deepEqual(t.shown.at(-1), [0, null]);
});

test("the pauses get longer and stay at the last, and an answer that gets through starts them anew", async () => {
  const t = setup();
  t.says = down;
  const sent = t.outbox.answer(7, 100, result("casa"));
  await sent.delayed;
  for (const ms of [...PAUSES_MS, PAUSES_MS.at(-1), PAUSES_MS.at(-1)]) await t.after(ms);
  assert.equal(t.calls.length, 1 + PAUSES_MS.length + 2);
  assert.deepEqual(t.shown.at(-1), [1, UNREACHABLE]);
  t.says = () => "ok";
  await t.after(PAUSES_MS.at(-1));
  assert.equal(await sent.done, "ok");
  assert.deepEqual(t.shown.at(-1), [0, null]);
  t.says = down;
  t.outbox.answer(7, 101, result("casa"));
  await settle();
  await t.after(PAUSES_MS[0]);
});

test("a new answer doesn't wait for the pause to be over, and goes after the old one", async () => {
  const t = setup();
  t.says = down;
  t.outbox.answer(7, 100, result("casa"));
  await settle();
  t.says = () => "ok";
  await t.outbox.answer(7, 101, result("perro")).done;
  assert.deepEqual(t.calls.map(([, , round]) => round), [100, 100, 101]);
  assert.deepEqual(t.timers, []);
});

test("what Tilde can't save is sent again as well: a full disk isn't for ever", async () => {
  const t = setup();
  t.says = () => DISK_FULL;
  const sent = t.outbox.answer(7, 100, result("casa"));
  await sent.delayed;
  assert.deepEqual(t.shown.at(-1), [1, DISK_FULL]);
  t.says = () => "ok";
  t.outbox.retry();
  assert.equal(await sent.done, "ok");
});

test("a Tilde that says nothing counts as one that isn't there, until it does", async () => {
  const t = setup();
  let answer;
  t.says = () => new Promise((resolve) => (answer = resolve));
  const first = t.outbox.answer(7, 100, result("casa"));
  await t.after(PATIENCE_MS);
  await first.delayed;
  assert.deepEqual(t.shown.at(-1), [1, TILDE_IS_SLOW]);
  // whoever comes next doesn't wait for it again
  await t.outbox.answer(7, 101, result("perro")).delayed;
  assert.equal(t.calls.length, 1);
  answer("late");
  assert.equal(await first.done, "late");
  assert.deepEqual(t.shown.at(-1), [1, null]);
});

test("one session that can't be saved doesn't hold up another", async () => {
  const t = setup();
  t.says = (_, session) => (session === 7 ? DISK_FULL : "ok");
  t.outbox.answer(7, 100, result("casa"));
  const finish = t.outbox.finish(7);
  await settle();
  assert.equal(await t.outbox.answer(8, 100, result("perro")).done, "ok");
  assert.equal(await t.outbox.finish(8).done, "ok");
  assert.deepEqual(t.shown.at(-1), [1, DISK_FULL]);
  // and the finish of the first still comes after its answer
  assert.ok(!t.calls.some(([name, session]) => name === "finish" && session === 7));
  t.says = () => "ok";
  t.outbox.retry();
  await finish.done;
  assert.deepEqual(t.calls.slice(-2), [["submit", 7, 100, result("casa")], ["finish", 7]]);
});

test("a session that is gone takes all its answers along, and only its own", async () => {
  const t = setup();
  t.says = down;
  const lost = [t.outbox.answer(7, 100, result("casa")), t.outbox.undo(7, 100, null), t.outbox.finish(7)];
  const other = t.outbox.answer(8, 100, result("perro"));
  await settle();
  assert.deepEqual(t.shown.at(-1)[0], 2, "an answer and its undo are one answer");
  t.says = (_, session) => (session === 7 ? SESSION_GONE : "ok");
  const before = t.calls.length;
  t.outbox.retry();
  for (const each of lost) await assert.rejects(each.done, (e) => e === SESSION_GONE);
  assert.equal(await other.done, "ok");
  assert.equal(t.calls.length, before + 2);
  await settle();
  assert.equal(t.storage.length, 0);
  assert.deepEqual(t.shown.at(-1), [0, null]);
});

test("an undo that came too late is given up, and nothing else with it", async () => {
  const t = setup();
  t.says = (name) => (name === "undo" ? CANNOT_UNDO : "ok");
  const undo = t.outbox.undo(7, 100, null);
  const next = t.outbox.answer(7, 101, result("casa"));
  await assert.rejects(undo.done, (e) => e === CANNOT_UNDO);
  assert.equal(await next.done, "ok");
});

test("what didn't arrive before the page was closed is sent the next time, in order, but no finish", async () => {
  const closed = setup();
  closed.says = down;
  closed.outbox.answer(7, 100, result("casa"));
  closed.outbox.undo(7, 100, "not_heard");
  closed.outbox.answer(7, 101, result("perro"));
  closed.outbox.finish(7);
  closed.outbox.answer(8, 100, result("gato"));
  await settle();
  assert.equal(closed.storage.length, 2);
  closed.storage.setItem("tilde-sound", "on");

  const t = setup(closed.storage);
  assert.equal(await t.outbox.sendLeftovers(), false);
  assert.deepEqual(t.calls, [
    ["submit", 7, 100, result("casa")],
    ["undo", 7, 100, "not_heard"],
    ["submit", 7, 101, result("perro")],
    ["submit", 8, 100, result("gato")],
  ]);
  assert.equal(t.storage.length, 1, "what isn't the outbox's is left alone");
  // and nothing is sent a third time
  assert.equal(await setup(closed.storage).outbox.sendLeftovers(), false);
});

test("leftovers of a session that is gone are lost, and it says so", async () => {
  const closed = setup();
  closed.says = down;
  closed.outbox.answer(7, 100, result("casa"));
  await settle();
  const t = setup(closed.storage);
  t.says = () => SESSION_GONE;
  assert.equal(await t.outbox.sendLeftovers(), true);
  assert.equal(t.storage.length, 0);
  // an undo that comes too late is no answer lost
  const late = setup();
  late.says = down;
  late.outbox.undo(7, 100, null);
  await settle();
  const again = setup(late.storage);
  again.says = () => CANNOT_UNDO;
  assert.equal(await again.outbox.sendLeftovers(), false);
});

test("without a storage, or with rubbish in it, what waits is sent all the same", async () => {
  const broken = {
    get length() {
      throw new Error("switched off");
    },
    setItem() {
      throw new Error("full");
    },
  };
  const t = setup(broken);
  assert.equal(await t.outbox.sendLeftovers(), false);
  t.says = down;
  const sent = t.outbox.answer(7, 100, result("casa"));
  await settle();
  t.says = () => "ok";
  t.outbox.retry();
  assert.equal(await sent.done, "ok");

  const rubbish = fakeStorage();
  rubbish.setItem("tilde-unsent-7", "{half");
  rubbish.setItem("tilde-unsent-8", JSON.stringify([{ kind: "answer", sessionId: 8, roundId: 1, result: result("casa") }]));
  const u = setup(rubbish);
  await u.outbox.sendLeftovers();
  assert.equal(u.calls.length, 1);
  assert.equal(rubbish.length, 0);
});
