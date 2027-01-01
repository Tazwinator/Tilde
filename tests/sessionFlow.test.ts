// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
// The session controller behind /play and /sidecar, driven with a fake clock
// and an api whose calls the test answers by hand.
import { test } from "node:test";
import assert from "node:assert/strict";
import { comboMilestone, createFlow, initialView, KNOWN_ALREADY, mergeBadges, playRevealMs, resolveKind, PLAY_REVEAL_MS, SPOKEN_ANSWER_REVEAL_MS } from "../src/lib/sessionFlow.ts";
import { createOutbox, PATIENCE_MS, PAUSES_MS } from "../src/lib/outbox.ts";
import { CANNOT_UNDO, LOST_ANSWERS, SESSION_GONE } from "../src/lib/errors.ts";

function fakeClock() {
  let now = 0;
  let nextId = 0;
  const timers = new Map();
  return {
    setTimeout(fn, ms) {
      timers.set(++nextId, { at: now + ms, fn });
      return nextId;
    },
    clearTimeout(id) {
      timers.delete(id);
    },
    now: () => now,
    /** Moves time on, running the timers that come due, in order. */
    tick(ms) {
      const end = now + ms;
      for (;;) {
        let due = null;
        for (const [id, t] of timers) {
          if (t.at <= end && (due === null || t.at < due.at)) due = { id, ...t };
        }
        if (!due) break;
        timers.delete(due.id);
        now = due.at;
        due.fn();
      }
      now = end;
    },
    waiting: () => timers.size,
  };
}

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

/** Lets every promise callback that is ready run. */
const settle = () => new Promise((resolve) => setImmediate(resolve));

const badge = (id) => ({ id, name: id, description: "", earnedAt: 1 });

const feedback = (over = {}) => ({ correctAnswer: null, xpGained: 10, combo: 1, levelUp: null, newBadges: [], ...over });

const summaryOf = (over = {}) => ({
  xp: 30,
  rounds: 3,
  correct: 3,
  minutes: 1,
  newWords: [],
  accuracy: 1,
  levelUp: null,
  newBadges: [],
  bestCombo: 3,
  ...over,
});

const choice = (id) => ({ type: "choice", id, wordId: id, prompt: "casa", promptLang: "es", options: ["a", "b"], answerIndex: 0, audioBase64: null });

const intro = (id) => ({
  type: "new_word",
  id,
  word: { wordId: id, lemma: "casa", pos: "noun", rank: 1, glossEn: "house", glossEs: null },
  exampleEs: null,
  exampleEn: null,
  audioBase64: null,
});

const speak = (id) => ({ type: "speak", id, wordId: id, sentenceEs: "Hay una casa.", sentenceEn: "There is a house.", audioBase64: null });

const sessionOf = (n, sessionId = 7) => ({ sessionId, kind: "quick", rounds: Array.from({ length: n }, (_, i) => choice(100 + i)) });

/**
 * A flow over fakes. Every api call is logged and stays open until the test
 * settles it. `reveal` is every round's reveal time, or a function of the round.
 */
function setup({ requested = "quick", fixedKind, reveal = 700, withSettings = true } = {}) {
  const clock = fakeClock();
  const log = [];
  const open = { settings: [], start: [], submit: [], undo: [], finish: [] };
  const call = (queue, entry) => {
    log.push(entry);
    const d = deferred();
    queue.push(d);
    return d.promise;
  };
  const finishSession = (sid) => call(open.finish, ["finishSession", sid]);
  const api = { startSession: (kind) => call(open.start, ["startSession", kind]), finishSession };
  // it has a clock of its own, so that a test can count the flow's timers
  const wire = fakeClock();
  const outbox = createOutbox({
    api: {
      submitRound: (sid, rid, result) => call(open.submit, ["submitRound", sid, rid, result]),
      undoRound: (sid, rid, reason) => call(open.undo, ["undoRound", sid, rid, reason]),
      finishSession,
    },
    clock: wire,
    store: { read: () => [], write() {} },
  });
  if (withSettings) api.getSettings = () => call(open.settings, ["getSettings"]);

  const seen = { celebrated: [], errors: [], feedbacks: [], combosBefore: [], dones: [] };
  const view = initialView();
  const flow = createFlow(
    view,
    {
      api,
      outbox,
      clock,
      celebrate: (badges) => seen.celebrated.push(badges.map((b) => b.id)),
      reportError: (e) => seen.errors.push(e),
      flashText: () => "¡Bien!",
      onFeedback: (fb, comboBefore) => {
        seen.feedbacks.push(fb);
        seen.combosBefore.push(comboBefore);
      },
      onDone: (s) => seen.dones.push(s),
      revealMs: typeof reveal === "function" ? reveal : () => reveal,
    },
    { requested, fixedKind },
  );
  const calls = (name) => log.filter((c) => c[0] === name);
  return { clock, wire, outbox, log, open, view, flow, seen, calls };
}

/** A flow that is showing round 0 of an n-round session. */
async function playing(n = 3, opts = {}) {
  const t = setup(opts);
  void t.flow.start();
  if (t.open.settings[0]) t.open.settings[0].resolve({ definitionLang: "es", sessionLength: "standard" });
  t.open.start[0].resolve(sessionOf(n));
  await settle();
  assert.equal(t.view.phase, "playing");
  return t;
}

/** Answers the round on screen and lets its submit come back. */
async function answerNow(t, correct = true, fb = feedback(), details = undefined) {
  const at = t.open.submit.length;
  void t.flow.answer(correct, details);
  t.open.submit[at].resolve(fb);
  await settle();
}

// ---------- which session ----------

test("a bare /play uses the saved session length", async () => {
  assert.equal(resolveKind(null, "quick"), "quick");
  assert.equal(resolveKind(null, "nonsense"), "standard");
  assert.equal(resolveKind("deep", "quick"), "deep");
  assert.equal(resolveKind("sidecar", "quick"), "quick");
  assert.equal(resolveKind("foo", undefined), "standard");
  assert.equal(resolveKind("review_only", "deep"), "review_only");
  assert.equal(resolveKind("articles_phrases", "deep"), "articles_phrases");
  assert.equal(resolveKind("tricky_words", "deep"), "tricky_words");
  // review_only is something you ask for, not a session length
  assert.equal(resolveKind(null, "review_only"), "standard");

  // and the flow asks for the settings first, then starts that kind
  const t = setup({ requested: null });
  void t.flow.start();
  assert.deepEqual(t.log, [["getSettings"]]);
  t.open.settings[0].resolve({ definitionLang: "es", sessionLength: "deep" });
  await settle();
  assert.deepEqual(t.calls("startSession"), [["startSession", "deep"]]);
  t.open.start[0].resolve(sessionOf(2));
  await settle();
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.kind, "deep");
  assert.equal(t.view.definitionLang, "es");
});

test("a kind in the URL starts at once, alongside the settings", async () => {
  const t = setup({ requested: "review_only" });
  void t.flow.start();
  assert.deepEqual(t.log, [["getSettings"], ["startSession", "review_only"]]);
  // nothing shows until both are in: rounds need the definition language
  t.open.start[0].resolve(sessionOf(2));
  await settle();
  assert.equal(t.view.phase, "loading");
  t.open.settings[0].resolve({ definitionLang: "es", sessionLength: "quick" });
  await settle();
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.kind, "review_only");
});

test("a kind the page can't run is ignored in favour of the saved default", async () => {
  const t = setup({ requested: "foo" });
  void t.flow.start();
  t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "quick" });
  await settle();
  assert.deepEqual(t.calls("startSession"), [["startSession", "quick"]]);
});

test("the sidecar's fixed kind needs no settings", async () => {
  const t = setup({ requested: null, fixedKind: "sidecar", withSettings: false });
  void t.flow.start();
  assert.deepEqual(t.log, [["startSession", "sidecar"]]);
  t.open.start[0].resolve(sessionOf(1));
  await settle();
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.kind, "sidecar");
});

test("start() twice starts one session", async () => {
  const t = setup();
  void t.flow.start();
  void t.flow.start();
  assert.equal(t.calls("startSession").length, 1);
});

test("no rounds means the empty state, and the empty session is closed at once", async () => {
  const t = setup({ requested: "review_only" });
  void t.flow.start();
  t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "standard" });
  t.open.start[0].resolve(sessionOf(0));
  await settle();
  assert.equal(t.view.phase, "empty");
  assert.equal(t.view.kind, "review_only");
  // not left open in the backend for as long as the empty screen is up
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 7]]);
  // its all-zero summary is not a session played: the empty screen stays
  t.open.finish[0].resolve(summaryOf({ xp: 0, rounds: 0, correct: 0, accuracy: 0, bestCombo: 0, newBadges: [badge("x")] }));
  await settle();
  assert.equal(t.view.phase, "empty");
  assert.equal(t.view.summary, null);
  assert.deepEqual(t.seen.dones, []);
  assert.deepEqual(t.seen.celebrated, []);
  // and leaving, either way, doesn't close it a second time
  await t.flow.exit();
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
});

test("the sidecar's empty session is closed at once too, whatever becomes of the call", async () => {
  const t = setup({ fixedKind: "sidecar", requested: null, withSettings: false });
  void t.flow.start();
  t.open.start[0].resolve({ ...sessionOf(0, 12), kind: "sidecar" });
  await settle();
  assert.equal(t.view.phase, "empty");
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 12]]);
  // nobody played it: a finish that fails here is not the player's problem
  t.open.finish[0].reject(new Error("gone"));
  await settle();
  assert.equal(t.view.phase, "empty");
  assert.equal(t.seen.errors.length, 0);
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
});

test("a session that can't start shows the error state", async () => {
  const t = setup();
  void t.flow.start();
  t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "standard" });
  t.open.start[0].reject(new Error("boom"));
  await settle();
  assert.equal(t.view.phase, "error");
  assert.equal(t.seen.errors.length, 1);
  assert.equal(t.view.session, null);
});

test("no session where one was asked for is a failure, not a wait without end", async () => {
  const t = setup();
  void t.flow.start();
  t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "standard" });
  t.open.start[0].resolve(null);
  await settle();
  assert.equal(t.view.phase, "error");
  assert.equal(t.seen.errors.length, 1);
});

test("when the settings fail, the session that started alongside is closed", async () => {
  const t = setup();
  void t.flow.start();
  t.open.start[0].resolve(sessionOf(2, 42));
  t.open.settings[0].reject(new Error("no settings"));
  await settle();
  assert.equal(t.view.phase, "error");
  assert.equal(t.seen.errors.length, 1);
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 42]]);
  assert.equal(t.view.session, null);
});

// ---------- leaving ----------

test("a session that arrives after leaving is finished and never shown", async () => {
  const t = setup();
  void t.flow.start();
  t.flow.leave();
  t.open.settings[0].resolve({ definitionLang: "es", sessionLength: "standard" });
  t.open.start[0].resolve(sessionOf(3, 99));
  await settle();
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 99]]);
  assert.equal(t.view.session, null);
  assert.equal(t.view.phase, "loading");
  assert.equal(t.view.definitionLang, "en");
  // and a finish that fails there is nobody's business
  t.open.finish[0].reject(new Error("late"));
  await settle();
  assert.equal(t.seen.errors.length, 0);
});

test("leaving before the kind is known starts no session at all", async () => {
  const t = setup({ requested: null });
  void t.flow.start();
  t.flow.leave();
  t.open.settings[0].resolve({ definitionLang: "es", sessionLength: "deep" });
  await settle();
  assert.equal(t.calls("startSession").length, 0);
  assert.equal(t.view.phase, "loading");
});

test("an answer given just before leaving is still graded, then the session finished", async () => {
  const t = await playing(1);
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound").length, 1, "the answer goes out at once, not after the reveal");
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 0, "the finish waits for the answer in flight");
  t.open.submit[0].resolve(feedback());
  await settle();
  assert.deepEqual(
    t.log.slice(-2).map((c) => c[0]),
    ["submitRound", "finishSession"],
  );
  assert.equal(t.calls("finishSession").length, 1);
  t.open.finish[0].resolve(summaryOf());
  t.clock.tick(5000);
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  assert.equal(t.seen.dones.length, 0);
  assert.equal(t.seen.feedbacks.length, 0);
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.summary, null);
  assert.equal(t.view.xp, 0);
});

test("nothing advances after leaving", async () => {
  const t = await playing(3);
  await answerNow(t);
  assert.equal(t.seen.feedbacks.length, 1);
  assert.equal(t.clock.waiting(), 1, "the reveal is running");
  t.flow.leave();
  assert.equal(t.clock.waiting(), 0, "no timer is left running");
  t.clock.tick(5000);
  await settle();
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.flash, null);
  assert.equal(t.seen.feedbacks.length, 1);
  assert.equal(t.seen.dones.length, 0);
  // a late key press on the dying page does nothing
  void t.flow.answer(true);
  t.flow.continue();
  t.flow.setPaused(false);
  await settle();
  assert.equal(t.calls("submitRound").length, 1);
  assert.equal(t.view.idx, 0);
  // the session is closed once
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
});

test("a round that was waiting behind the exit dialog doesn't appear after leaving", async () => {
  const t = await playing(3);
  t.flow.setPaused(true);
  await answerNow(t);
  t.clock.tick(700);
  t.flow.leave();
  // the dialog closing as the page goes
  t.flow.setPaused(false);
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.flash, null);
  assert.equal(t.clock.waiting(), 0);
});

test("leaving takes down the pill's timer too", async () => {
  const t = await playing(3);
  await answerNow(t);
  t.clock.tick(700);
  assert.ok(t.view.flash);
  assert.equal(t.clock.waiting(), 1);
  t.flow.leave();
  assert.equal(t.clock.waiting(), 0);
});

test("badges from a finish nobody is there to see are still announced", async () => {
  const t = await playing(2);
  await answerNow(t);
  t.flow.leave();
  await settle();
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("minutes-60")] }));
  await settle();
  assert.deepEqual(t.seen.celebrated, [["minutes-60"]]);
  assert.equal(t.seen.dones.length, 0);
});

test("leaving while the last round's finish is in flight announces its badges and shows nothing", async () => {
  const t = await playing(1);
  await answerNow(t);
  t.clock.tick(700);
  assert.equal(t.calls("finishSession").length, 1);
  t.flow.leave();
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("words-50")] }));
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.view.phase, "playing");
  assert.equal(t.seen.dones.length, 0);
});

test("leaving via ✕ celebrates what the finish awarded", async () => {
  const t = await playing(3);
  await answerNow(t);
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 7]]);
  assert.equal(exited, false, "the caller navigates only once the finish is back");
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("ten-sessions")] }));
  await settle();
  assert.equal(exited, true);
  assert.deepEqual(t.seen.celebrated, [["ten-sessions"]]);
  // the navigation that follows tears the page down: no second finish
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  assert.equal(t.seen.dones.length, 0);
  assert.equal(t.view.phase, "playing");
  // nor does a second click on "Salir"
  await t.flow.exit();
  assert.equal(t.calls("finishSession").length, 1);
});

test("✕ right after an answer waits for its grade before finishing", async () => {
  const t = await playing(3);
  void t.flow.answer(false);
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  assert.equal(t.calls("finishSession").length, 0);
  t.open.submit[0].resolve(feedback({ newBadges: [badge("combo-10")] }));
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  t.open.finish[0].resolve(summaryOf());
  await settle();
  assert.equal(exited, true);
  // the round's badge is announced even though the page no longer updates
  assert.deepEqual(t.seen.celebrated, [["combo-10"]]);
  assert.equal(t.view.xp, 0);
  assert.equal(t.clock.waiting(), 0);
});

test("a finish that fails on the way out holds nobody up, and is tried again until it is there", async () => {
  const t = await playing(3);
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  t.open.finish[0].reject(new Error("no finish"));
  await settle();
  assert.equal(exited, true);
  assert.equal(t.seen.errors.length, 0, "nothing is lost, so nothing is wrong");
  t.wire.tick(PAUSES_MS[0]);
  assert.equal(t.calls("finishSession").length, 2);
  t.open.finish[1].resolve(summaryOf({ newBadges: [badge("ten-sessions")] }));
  await settle();
  assert.deepEqual(t.seen.celebrated, [["ten-sessions"]]);
});

test("Salir doesn't wait for a Tilde that says nothing", async () => {
  const t = await playing(3);
  void t.flow.answer(true);
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  t.wire.tick(PATIENCE_MS - 1);
  await settle();
  assert.equal(exited, false);
  t.wire.tick(1);
  await settle();
  assert.equal(exited, true);
  // the answer and the finish still get there
  t.open.submit[0].resolve(feedback());
  await settle();
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 7]]);
});

test("Salir while the last round's finish is on its way doesn't finish the session twice", async () => {
  const t = await playing(1);
  await answerNow(t);
  t.clock.tick(700);
  assert.equal(t.calls("finishSession").length, 1);
  // ✕, then "Salir", before the finish is back
  t.flow.setPaused(true);
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  assert.equal(exited, true, "there is no finish of its own to wait for");
  assert.equal(t.calls("finishSession").length, 1);
  assert.deepEqual(t.seen.celebrated, []);
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("words-50")] }));
  await settle();
  // the summary that would have listed them never shows: a toast does
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.summary, null);
  assert.equal(t.seen.dones.length, 0);
  // the dialog closing and the page going change nothing more
  t.flow.setPaused(false);
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.view.phase, "playing");
});

test("leaving while a miss is held finishes the session once", async () => {
  const t = await playing(3, { reveal: 650 });
  void t.flow.answer(false);
  t.open.submit[0].resolve(feedback());
  await settle();
  t.clock.tick(3000);
  assert.equal(t.view.held, true);
  // Esc in the sidecar
  t.flow.leave();
  await settle();
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 7]]);
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("sidecar-hour")] }));
  await settle();
  assert.deepEqual(t.seen.celebrated, [["sidecar-hour"]]);
  // an Enter on the dying page doesn't bring the next round up
  t.flow.continue();
  t.clock.tick(5000);
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.held, true);
  assert.equal(t.view.phase, "playing");
  assert.equal(t.seen.dones.length, 0);
  assert.equal(t.clock.waiting(), 0);
  // the teardown that follows the navigation
  t.flow.leave();
  await settle();
  assert.equal(t.calls("finishSession").length, 1);
  assert.equal(t.calls("submitRound").length, 1);
});

// ---------- answering ----------

test('a miss says whether it was a "No lo sé", and the next one says so for itself', async () => {
  const t = await playing(3);
  await answerNow(t, false, feedback({ correctAnswer: "casa" }), { dontKnow: true });
  assert.deepEqual([t.view.held, t.view.dontKnow], [true, true]);
  t.flow.continue();
  await settle();
  assert.equal(t.view.held, false);
  await answerNow(t, false, feedback({ correctAnswer: "casa" }));
  assert.deepEqual([t.view.held, t.view.dontKnow], [true, false]);
});

test("an answer is graded at once and the next round appears after the reveal", async () => {
  const t = await playing(3);
  t.clock.tick(4000);
  void t.flow.answer(true, { quality: 2, given: "b", wordCorrect: true });
  assert.deepEqual(t.calls("submitRound"), [
    ["submitRound", 7, 100, { roundIndex: 0, correct: true, durationMs: 4000, quality: 2, missedWordIds: [], given: "b", wordCorrect: true }],
  ]);
  assert.equal(t.view.answering, true);
  t.open.submit[0].resolve(feedback({ xpGained: 12, combo: 4 }));
  await settle();
  // the score moves with the grade; the round stays up for the reveal
  assert.equal(t.view.xp, 12);
  assert.equal(t.view.combo, 4);
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.flash, null);
  t.clock.tick(699);
  assert.equal(t.view.idx, 0);
  t.clock.tick(1);
  assert.equal(t.view.idx, 1);
  assert.equal(t.view.answering, false);
  assert.deepEqual(t.view.flash, { text: "¡Bien!", seq: 1 });

  // the next round's time starts when it appears: the reveal isn't counted
  t.clock.tick(2500);
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound")[1][3].durationMs, 2500);
  assert.equal(t.calls("submitRound")[1][3].roundIndex, 1);
  assert.equal(t.calls("submitRound")[1][2], 101);
  assert.equal(t.calls("submitRound")[1][3].quality, null);
  assert.deepEqual(t.calls("submitRound")[1][3].missedWordIds, []);
  assert.equal(t.calls("submitRound")[1][3].given, null);
  assert.equal(t.calls("submitRound")[1][3].wordCorrect, null);
});

test("a slow submit eats into the reveal instead of adding to it", async () => {
  const t = await playing(3);
  void t.flow.answer(true);
  t.clock.tick(500);
  t.open.submit[0].resolve(feedback());
  await settle();
  t.clock.tick(199);
  assert.equal(t.view.idx, 0);
  t.clock.tick(1);
  assert.equal(t.view.idx, 1);

  // slower than the reveal: the next round comes as soon as the grade is in
  void t.flow.answer(true);
  t.clock.tick(3000);
  t.open.submit[1].resolve(feedback());
  await settle();
  assert.equal(t.view.idx, 2);
});

test("«Ya me la sé» goes out as quality 4 and moves on as «¡Lo tengo!» does", async () => {
  // the value round_submit reads as "the player knows this word": the intro
  // card sends this constant, and the backend does not move with it
  assert.equal(KNOWN_ALREADY, 4);
  // what the intro card's two buttons report: (true, {}) and (true, { quality: KNOWN_ALREADY })
  for (const quality of [undefined, KNOWN_ALREADY]) {
    const t = setup({ reveal: (round) => PLAY_REVEAL_MS[round.type] });
    void t.flow.start();
    t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "standard" });
    t.open.start[0].resolve({ sessionId: 7, kind: "quick", rounds: [intro(100), choice(101)] });
    await settle();
    t.clock.tick(3000);
    void t.flow.answer(true, { quality });
    assert.deepEqual(t.calls("submitRound"), [
      ["submitRound", 7, 100, { roundIndex: 0, correct: true, durationMs: 3000, quality: quality ?? null, missedWordIds: [], given: null, wordCorrect: null }],
    ]);
    // an intro card is no answer: no XP, and the combo as it was
    t.open.submit[0].resolve(feedback({ xpGained: 0, combo: 0 }));
    await settle();
    // nothing to reveal on a card: its quiz is up at once
    assert.equal(t.view.idx, 1, `quality ${quality}`);
    assert.equal(t.view.answering, false);
    assert.equal(t.view.xp, 0);
    assert.equal(t.view.combo, 0);
    assert.equal(t.clock.waiting(), 1, "only the pill's timer");
  }
});

test("a round with nothing to reveal moves on with its grade", async () => {
  const t = await playing(3, { reveal: 0 });
  await answerNow(t);
  assert.equal(t.view.idx, 1);
  assert.equal(t.clock.waiting(), 1, "only the pill's timer");
});

test("a second answer to the same round is ignored", async () => {
  const t = await playing(3);
  void t.flow.answer(true);
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound").length, 1);
  t.open.submit[0].resolve(feedback());
  await settle();
  // still the same round on screen during the reveal
  void t.flow.answer(false);
  assert.equal(t.calls("submitRound").length, 1);
  t.clock.tick(700);
  assert.equal(t.view.idx, 1);
  assert.equal(t.view.xp, 10);
});

test("answers before the session is on screen are ignored", async () => {
  const t = setup();
  void t.flow.answer(true);
  void t.flow.start();
  void t.flow.answer(true);
  await settle();
  assert.equal(t.calls("submitRound").length, 0);
});

test("an answer that doesn't arrive is sent again, and the player goes on meanwhile", async () => {
  const t = await playing(3);
  void t.flow.answer(true);
  t.open.submit[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.idx, 0);
  t.clock.tick(700);
  assert.equal(t.view.idx, 1);
  assert.equal(t.view.answering, false);
  // no grade yet, so no praise and no score; and no error, for nothing is lost
  assert.equal(t.view.flash, null);
  assert.equal(t.view.xp, 0);
  assert.equal(t.seen.errors.length, 0);

  // the next round can be answered, and nobody waits for what can't be quick
  void t.flow.answer(false);
  await settle();
  assert.equal(t.view.held, true);
  assert.deepEqual(t.calls("submitRound").map((c) => c[2]), [100, 100], "in order: the first one again");

  // it is back, and so is the score; the party for a round that is gone is not
  t.open.submit[1].resolve(feedback({ combo: 1, newBadges: [badge("words-50")] }));
  await settle();
  t.open.submit[2].resolve(feedback({ xpGained: 1, combo: 0 }));
  await settle();
  assert.deepEqual(t.calls("submitRound").map((c) => c[2]), [100, 100, 101]);
  assert.deepEqual(t.calls("submitRound")[1], t.calls("submitRound")[0], "word for word what it was");
  assert.deepEqual([t.view.xp, t.view.combo], [11, 0]);
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.seen.feedbacks.length, 0);
  assert.equal(t.view.idx, 1);
});

test("an answer that hangs holds the player up for five seconds, once", async () => {
  const t = await playing(4);
  void t.flow.answer(true);
  t.clock.tick(PATIENCE_MS);
  t.wire.tick(PATIENCE_MS - 1);
  await settle();
  assert.equal(t.view.idx, 0);
  t.wire.tick(1);
  await settle();
  assert.equal(t.view.idx, 1);
  void t.flow.answer(true);
  await settle();
  t.clock.tick(700);
  assert.equal(t.view.idx, 2);
  assert.equal(t.calls("submitRound").length, 1, "the second waits for its turn");
});

test("a session that is gone ends at once, and says what was lost with it", async () => {
  const t = await playing(4);
  await answerNow(t);
  t.clock.tick(700);
  // one waits already, the next is being given
  void t.flow.answer(true);
  t.open.submit[1].reject(new Error("no connection"));
  await settle();
  t.clock.tick(700);
  void t.flow.answer(false);
  t.open.submit[2].reject(SESSION_GONE);
  await settle();
  assert.equal(t.view.phase, "error");
  assert.notEqual(t.view.session, null, "for the error screen to tell it from one that never started");
  assert.equal(t.view.lost, 2);
  assert.equal(t.seen.errors.length, 0, "the screen itself says it");
  // nothing more is sent, now or later
  t.clock.tick(60000);
  t.wire.tick(60000);
  t.flow.continue();
  t.flow.leave();
  await settle();
  assert.equal(t.calls("submitRound").length, 3);
  assert.equal(t.calls("finishSession").length, 0);
  assert.equal(t.view.phase, "error");
});

test("what is lost after leaving is said, once", async () => {
  const t = await playing(4);
  void t.flow.answer(true);
  t.open.submit[0].reject(new Error("no connection"));
  await settle();
  t.clock.tick(700);
  void t.flow.answer(true);
  t.flow.leave();
  await settle();
  t.open.submit[1].reject(SESSION_GONE);
  await settle();
  assert.deepEqual(t.seen.errors, [LOST_ANSWERS]);
});

test("the last answer finishes the session and shows the summary", async () => {
  const t = await playing(2);
  await answerNow(t);
  t.clock.tick(700);
  await answerNow(t);
  assert.equal(t.calls("finishSession").length, 0);
  t.clock.tick(700);
  assert.deepEqual(t.calls("finishSession"), [["finishSession", 7]]);
  assert.equal(t.view.phase, "playing");
  const s = summaryOf();
  t.open.finish[0].resolve(s);
  await settle();
  assert.equal(t.view.phase, "done");
  assert.deepEqual(t.view.summary, s);
  assert.deepEqual(t.seen.dones, [s]);
  // the round is over: nothing more is graded or finished
  void t.flow.answer(true);
  t.flow.leave();
  await settle();
  assert.equal(t.calls("submitRound").length, 2);
  assert.equal(t.calls("finishSession").length, 1);
});

test("a finish that fails says so, and the summary comes when it gets there", async () => {
  const t = await playing(1);
  await answerNow(t);
  t.clock.tick(700);
  t.open.finish[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.phase, "saving");
  assert.equal(t.seen.errors.length, 0);
  assert.equal(t.seen.dones.length, 0);
  t.wire.tick(PAUSES_MS[0]);
  t.open.finish[1].resolve(summaryOf());
  await settle();
  assert.equal(t.view.phase, "done");
  assert.equal(t.seen.dones.length, 1);
});

test("the summary waits for the answers that are still on their way", async () => {
  const t = await playing(2, { reveal: 0 });
  for (let i = 0; i < 2; i++) {
    void t.flow.answer(true);
    t.open.submit[i].reject(new Error("no connection"));
    await settle();
  }
  assert.equal(t.view.phase, "saving");
  assert.equal(t.calls("finishSession").length, 0);
  // "Reintentar"
  t.outbox.retry();
  t.open.submit[2].resolve(feedback());
  await settle();
  t.open.submit[3].resolve(feedback({ combo: 2 }));
  await settle();
  assert.deepEqual(t.calls("submitRound").map((c) => c[2]), [100, 100, 100, 101]);
  t.open.finish[0].resolve(summaryOf());
  await settle();
  assert.equal(t.view.phase, "done");
  assert.equal(t.view.xp, 20);
});

test("a session that is gone before its finish ends on the error screen, with nothing lost", async () => {
  for (const first of [() => SESSION_GONE, () => new Error("no connection")]) {
    const t = await finishing();
    t.open.finish[0].reject(first());
    await settle();
    t.wire.tick(PAUSES_MS[0]);
    t.open.finish[1]?.reject(SESSION_GONE);
    await settle();
    assert.equal(t.view.phase, "error");
    assert.equal(t.view.lost, 0);
    assert.equal(t.seen.errors.length, 0);
  }
});

test("a sound or confetti that throws doesn't strand the session", async () => {
  const t = setup();
  // the same flow, but its page callbacks all blow up
  const view = initialView();
  const errors = [];
  const at = (answer) => ({ done: Promise.resolve(answer), delayed: new Promise(() => {}) });
  const boom = () => {
    throw new Error("no audio device");
  };
  const flow = createFlow(
    view,
    {
      api: {
        getSettings: () => Promise.resolve({ definitionLang: "en", sessionLength: "standard" }),
        startSession: () => Promise.resolve(sessionOf(1)),
      },
      outbox: {
        answer: () => at(feedback({ newBadges: [badge("combo-10")] })),
        finish: () => at(summaryOf()),
      },
      clock: t.clock,
      celebrate: boom,
      reportError: (e) => errors.push(e),
      flashText: boom,
      onFeedback: boom,
      onDone: boom,
      revealMs: () => 700,
    },
    { requested: "quick" },
  );
  await flow.start();
  await flow.answer(true);
  t.clock.tick(700);
  await settle();
  assert.equal(view.phase, "done");
  assert.equal(errors.length, 4);
});

// ---------- the pill ----------

test("a new pill gets its full time", async () => {
  const t = await playing(4, { reveal: 0 });
  await answerNow(t); // t=0: its pill is due down at 900
  assert.deepEqual(t.view.flash, { text: "¡Bien!", seq: 1 });
  t.clock.tick(300);
  await answerNow(t); // t=300: the next one, due down at 1200
  assert.deepEqual(t.view.flash, { text: "¡Bien!", seq: 2 });
  assert.equal(t.clock.waiting(), 1, "the first pill's timer is gone, not left to fire later");
  t.clock.tick(600); // t=900
  assert.equal(t.view.flash.seq, 2);
  t.clock.tick(299); // t=1199
  assert.ok(t.view.flash, "still up just before its 900 ms are over");
  t.clock.tick(1); // t=1200
  assert.equal(t.view.flash, null);
});

// ---------- badges ----------

test("round badges are celebrated at once and kept for the summary", async () => {
  const t = await playing(2);
  await answerNow(t, true, feedback({ newBadges: [badge("combo-10")] }));
  assert.deepEqual(t.seen.celebrated, [["combo-10"]]);
  assert.deepEqual(
    t.view.roundBadges.map((b) => b.id),
    ["combo-10"],
  );
  t.clock.tick(700);
  // a round with no badge announces nothing
  await answerNow(t);
  assert.equal(t.seen.celebrated.length, 1);
  t.clock.tick(700);
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("combo-10"), badge("words-50")] }));
  await settle();
  // the summary screen lists them all, each once; its own are not toasted again
  assert.deepEqual(
    mergeBadges(t.view.roundBadges, t.view.summary.newBadges).map((b) => b.id),
    ["combo-10", "words-50"],
  );
  assert.equal(t.seen.celebrated.length, 1);
});

test("confetti is for a combo that has just reached a multiple of five", () => {
  assert.equal(comboMilestone(4, 5), true);
  assert.equal(comboMilestone(9, 10), true);
  // an intro card, or a round sent twice, comes back with the combo unchanged
  assert.equal(comboMilestone(5, 5), false);
  assert.equal(comboMilestone(10, 10), false);
  assert.equal(comboMilestone(5, 6), false);
  assert.equal(comboMilestone(3, 4), false);
  // a miss
  assert.equal(comboMilestone(7, 0), false);
  assert.equal(comboMilestone(0, 0), false);
});

test("the page is told what the combo was before each answer", async () => {
  const t = await playing(4, { reveal: 0 });
  await answerNow(t, true, feedback({ combo: 5 }));
  // an intro card in between leaves the combo standing
  await answerNow(t, true, feedback({ combo: 5, xpGained: 0 }));
  await answerNow(t, false, feedback({ combo: 0 }));
  assert.deepEqual(t.seen.combosBefore, [0, 5, 5]);
  assert.deepEqual(
    t.seen.feedbacks.map((fb, i) => comboMilestone(t.seen.combosBefore[i], fb.combo)),
    [true, false, false],
  );
});

test("mergeBadges keeps the first of each, in order", () => {
  const a = badge("a");
  const again = { ...badge("a"), name: "later copy" };
  assert.deepEqual(mergeBadges([a, badge("b")], [again, badge("c")], []), [a, badge("b"), badge("c")]);
  assert.deepEqual(mergeBadges(), []);
});

// ---------- the exit dialog ----------

test("the next round waits while the exit dialog is open", async () => {
  const t = await playing(3);
  t.flow.setPaused(true);
  await answerNow(t);
  t.clock.tick(2000);
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.flash, null);
  // answering again behind the dialog does nothing
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound").length, 1);
  t.flow.setPaused(false);
  assert.equal(t.view.idx, 1);
  assert.equal(t.view.flash.seq, 1);
  // closing a dialog with nothing waiting changes nothing
  t.flow.setPaused(true);
  t.flow.setPaused(false);
  assert.equal(t.view.idx, 1);
});

test("the session doesn't finish under the exit dialog", async () => {
  const t = await playing(1);
  await answerNow(t);
  t.flow.setPaused(true);
  t.clock.tick(2000);
  assert.equal(t.calls("finishSession").length, 0);
  t.flow.setPaused(false);
  assert.equal(t.calls("finishSession").length, 1);
});

test("a dialog opened and closed within the reveal doesn't cut it short", async () => {
  const t = await playing(3);
  await answerNow(t);
  t.flow.setPaused(true);
  t.clock.tick(300);
  t.flow.setPaused(false);
  assert.equal(t.view.idx, 0);
  t.clock.tick(400);
  assert.equal(t.view.idx, 1);
});

/** The last round answered and revealed: finishSession is on its way, and ✕ is still on screen. */
async function finishing() {
  const t = await playing(1);
  await answerNow(t);
  t.clock.tick(700);
  assert.equal(t.calls("finishSession").length, 1);
  assert.equal(t.view.phase, "playing");
  return t;
}

test("a summary that arrives under the exit dialog waits for it to close", async () => {
  const t = await finishing();
  t.flow.setPaused(true);
  const s = summaryOf({ newBadges: [badge("words-50")] });
  t.open.finish[0].resolve(s);
  await settle();
  assert.equal(t.view.phase, "playing", "the screen doesn't change under the dialog");
  assert.equal(t.view.summary, null);
  assert.equal(t.seen.dones.length, 0);
  // "Seguir jugando"
  t.flow.setPaused(false);
  assert.equal(t.view.phase, "done");
  assert.deepEqual(t.view.summary, s);
  assert.deepEqual(t.seen.dones, [s]);
  // the summary lists its badges itself: no toast
  assert.deepEqual(t.seen.celebrated, []);
  // and it is shown once
  t.flow.setPaused(true);
  t.flow.setPaused(false);
  assert.equal(t.seen.dones.length, 1);
  assert.equal(t.calls("finishSession").length, 1);
});

test("a dialog closed again before the finish is back holds nothing up", async () => {
  const t = await finishing();
  t.flow.setPaused(true);
  t.flow.setPaused(false);
  assert.equal(t.view.phase, "playing");
  const s = summaryOf();
  t.open.finish[0].resolve(s);
  await settle();
  assert.equal(t.view.phase, "done");
  assert.deepEqual(t.seen.dones, [s]);
});

test("Salir on a session that finished under the exit dialog announces its badges", async () => {
  const t = await finishing();
  t.flow.setPaused(true);
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("words-50")] }));
  await settle();
  assert.deepEqual(t.seen.celebrated, [], "not yet: the summary may still get to list them");
  let exited = false;
  void t.flow.exit().then(() => (exited = true));
  await settle();
  assert.equal(exited, true);
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  // the dialog closing as the page goes brings no summary up
  t.flow.setPaused(false);
  t.flow.leave();
  await settle();
  assert.equal(t.view.phase, "playing");
  assert.equal(t.view.summary, null);
  assert.equal(t.seen.dones.length, 0);
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.calls("finishSession").length, 1);
});

test("a page torn down with its summary still behind the dialog announces the badges once", async () => {
  const t = await finishing();
  t.flow.setPaused(true);
  t.open.finish[0].resolve(summaryOf({ newBadges: [badge("words-50")] }));
  await settle();
  t.flow.leave();
  t.flow.leave();
  t.flow.setPaused(false);
  await settle();
  assert.deepEqual(t.seen.celebrated, [["words-50"]]);
  assert.equal(t.view.phase, "playing");
  assert.equal(t.seen.dones.length, 0);
  assert.equal(t.calls("finishSession").length, 1);
});

test("a finish that fails under the exit dialog says so when it closes", async () => {
  const t = await finishing();
  t.flow.setPaused(true);
  t.open.finish[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.phase, "playing");
  t.flow.setPaused(false);
  assert.equal(t.view.phase, "saving");
  assert.equal(t.seen.dones.length, 0);
  assert.equal(t.view.summary, null);

  // and if it got there in the meantime, that is what there is to see
  const u = await finishing();
  u.flow.setPaused(true);
  u.open.finish[0].reject(new Error("no connection"));
  await settle();
  u.outbox.retry();
  u.open.finish[1].resolve(summaryOf());
  await settle();
  assert.equal(u.view.phase, "playing");
  u.flow.setPaused(false);
  assert.equal(u.view.phase, "done");
});

test("a session that goes while the exit dialog is open ends when it closes", async () => {
  const t = await playing(3);
  void t.flow.answer(false);
  t.flow.setPaused(true);
  t.open.submit[0].reject(SESSION_GONE);
  await settle();
  assert.equal(t.view.phase, "playing");
  t.flow.setPaused(false);
  assert.equal(t.view.phase, "error");
  assert.equal(t.view.lost, 1);
});

// ---------- a miss waits ----------

test("a miss waits for the player to go on", async () => {
  const t = await playing(3, { reveal: 650 });
  void t.flow.answer(false);
  t.open.submit[0].resolve(feedback());
  await settle();
  t.clock.tick(5000);
  assert.equal(t.view.idx, 0);
  assert.equal(t.view.held, true);
  // the held round can't be answered a second time
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound").length, 1);
  t.flow.continue();
  assert.equal(t.view.held, false);
  assert.equal(t.view.idx, 1);
  assert.equal(t.view.answering, false);
  // Enter again is not a second continue
  t.flow.continue();
  assert.equal(t.view.idx, 1);
});

test("a right answer moves on by itself", async () => {
  const t = await playing(3, { reveal: 650 });
  void t.flow.answer(true);
  t.open.submit[0].resolve(feedback());
  await settle();
  assert.equal(t.view.held, false);
  t.clock.tick(650);
  assert.equal(t.view.idx, 1);
});

test("a held last round finishes on Enter", async () => {
  const t = await playing(1, { reveal: 650 });
  void t.flow.answer(false);
  t.open.submit[0].resolve(feedback());
  await settle();
  assert.equal(t.calls("finishSession").length, 0);
  t.flow.continue();
  assert.equal(t.calls("finishSession").length, 1);
});

test("a miss that hasn't arrived still waits for Enter", async () => {
  const t = await playing(2, { reveal: 650 });
  void t.flow.answer(false);
  t.open.submit[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.held, true);
  t.flow.continue();
  assert.equal(t.view.idx, 1);
});

test("a miss has no pill, a right answer that was held still gets its praise", async () => {
  const miss = await playing(3);
  void miss.flow.answer(false);
  miss.open.submit[0].resolve(feedback());
  await settle();
  miss.flow.continue();
  assert.equal(miss.view.idx, 1);
  assert.equal(miss.view.flash, null);

  const slip = await playing(3);
  void slip.flow.answer(true, { hold: true });
  slip.open.submit[0].resolve(feedback());
  await settle();
  slip.flow.continue();
  assert.equal(slip.view.flash.text, "¡Bien!");
});

test("one wrong pair is enough to wait, and the round is still right", async () => {
  const t = await playing(2);
  await answerNow(t, true, feedback(), { missedWordIds: [5] });
  t.clock.tick(5000);
  assert.equal(t.view.held, true);
  assert.equal(t.view.undo, "offered");
  assert.deepEqual(t.view.results, ["right"]);
  t.flow.continue();
  assert.equal(t.view.flash.text, "¡Bien!");
});

test("a right answer with something to read waits too, with nothing to take back", async () => {
  const t = await playing(2);
  await answerNow(t, true, feedback(), { hold: true });
  assert.equal(t.view.held, true);
  assert.equal(t.view.undo, "none");
  void t.flow.undo();
  assert.equal(t.calls("undoRound").length, 0);
});

// ---------- "No ha sido culpa mía" ----------

/** A flow on round 1 of 3 with a combo of 4 behind it, whose answer was a miss. */
async function missedOne() {
  const t = await playing(3);
  await answerNow(t, true, feedback({ combo: 4 }));
  t.clock.tick(700);
  await answerNow(t, false, feedback({ xpGained: 1, combo: 0 }));
  assert.equal(t.view.combo, 0);
  assert.equal(t.view.undo, "offered");
  return t;
}

test("a miss taken back no longer counts, and the round waits all the same", async () => {
  const t = await missedOne();
  void t.flow.undo();
  assert.deepEqual(t.calls("undoRound"), [["undoRound", 7, 101, null]]);
  assert.equal(t.view.undoing, true);
  // neither a second click nor an Enter gets ahead of it
  void t.flow.undo();
  t.flow.continue();
  assert.equal(t.calls("undoRound").length, 1);
  assert.equal(t.view.idx, 1);
  t.open.undo[0].resolve(feedback({ xpGained: 0, combo: 4 }));
  await settle();
  assert.equal(t.view.undoing, false);
  assert.equal(t.view.undo, "done");
  assert.equal(t.view.combo, 4);
  assert.equal(t.view.xp, 11, "the XP stays");
  assert.deepEqual(t.view.results, ["right", "undone"]);
  assert.equal(t.view.held, true);
  t.clock.tick(5000);
  assert.equal(t.view.idx, 1);

  t.flow.continue();
  assert.equal(t.view.idx, 2);
  assert.equal(t.view.flash, null);
  assert.equal(t.view.undo, "none", "the next round starts clean");
  assert.equal(t.view.reason, null);
  // the run goes on where it was: five right in a row is a milestone
  await answerNow(t, true, feedback({ combo: 5 }));
  assert.equal(t.seen.combosBefore.at(-1), 4);
});

test("the reason is asked for once, after the undo", async () => {
  const t = await missedOne();
  void t.flow.undo();
  t.open.undo[0].resolve(feedback({ combo: 4 }));
  await settle();
  void t.flow.undo(); // nothing new to say
  assert.equal(t.calls("undoRound").length, 1);
  void t.flow.undo("also_right");
  t.open.undo[1].resolve(feedback({ combo: 4 }));
  await settle();
  assert.deepEqual(t.calls("undoRound")[1], ["undoRound", 7, 101, "also_right"]);
  assert.equal(t.view.reason, "also_right");
  void t.flow.undo("not_heard");
  assert.equal(t.calls("undoRound").length, 2);
  assert.equal(t.view.held, true);
});

test("an undo that doesn't arrive is sent again, before anything that comes after it", async () => {
  const t = await missedOne();
  void t.flow.undo();
  t.open.undo[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.undoing, false);
  assert.equal(t.view.undo, "done", "it is taken back, whenever Tilde hears of it");
  assert.deepEqual(t.view.results, ["right", "undone"]);
  assert.equal(t.seen.errors.length, 0);
  t.flow.continue();
  assert.equal(t.view.idx, 2);
  void t.flow.answer(true);
  await settle();
  assert.equal(t.calls("undoRound").length, 2);
  assert.equal(t.calls("submitRound").length, 2);
  t.open.undo[1].resolve(feedback({ combo: 4 }));
  await settle();
  assert.equal(t.view.combo, 4);
  assert.equal(t.calls("submitRound").length, 3);
});

test("an undo that Tilde refuses says why, and doesn't stand in the way", async () => {
  const t = await missedOne();
  void t.flow.undo();
  t.open.undo[0].reject(CANNOT_UNDO);
  await settle();
  assert.deepEqual(t.seen.errors, [CANNOT_UNDO]);
  assert.equal(t.view.undo, "offered");
  assert.equal(t.view.combo, 0);
  assert.deepEqual(t.view.results, ["right", "miss"]);
  t.flow.continue();
  assert.equal(t.view.idx, 2);
  // and the next answer goes its way
  void t.flow.answer(true);
  assert.equal(t.calls("submitRound").length, 3);
});

test("a miss that hasn't arrived can be taken back too, and both get there in order", async () => {
  const t = await playing(2);
  void t.flow.answer(false);
  t.open.submit[0].reject(new Error("no connection"));
  await settle();
  assert.equal(t.view.undo, "offered");
  void t.flow.undo("not_heard");
  await settle();
  assert.equal(t.view.undo, "done");
  assert.equal(t.calls("undoRound").length, 0);
  t.open.submit[1].resolve(feedback({ combo: 0 }));
  await settle();
  assert.deepEqual(t.calls("undoRound"), [["undoRound", 7, 100, "not_heard"]]);
  t.open.undo[0].resolve(feedback({ combo: 3 }));
  await settle();
  assert.equal(t.view.combo, 3);
});

test("a match round with one slip stays right when that slip is taken back", async () => {
  const t = await playing(2);
  await answerNow(t, true, feedback({ combo: 1 }), { missedWordIds: [5] });
  void t.flow.undo();
  t.open.undo[0].resolve(feedback({ combo: 1 }));
  await settle();
  assert.equal(t.view.undo, "done");
  assert.deepEqual(t.view.results, ["right"]);
});

test("leaving right after an undo lets it get there before the finish", async () => {
  for (const way of ["leave", "exit"]) {
    const t = await missedOne();
    void t.flow.undo();
    void t.flow[way]();
    await settle();
    assert.equal(t.calls("finishSession").length, 0, way);
    t.open.undo[0].resolve(feedback({ combo: 4 }));
    await settle();
    assert.equal(t.calls("finishSession").length, 1, way);
    // the page is gone: nothing is written to it any more
    assert.equal(t.view.undo, "offered", way);
    assert.equal(t.view.combo, 0, way);
    void t.flow.undo();
    assert.equal(t.calls("undoRound").length, 1, way);
  }
});

test("nothing is taken back while no miss is on screen", async () => {
  const t = await playing(2);
  void t.flow.undo();
  void t.flow.answer(false);
  void t.flow.undo(); // the answer isn't graded yet
  t.open.submit[0].resolve(feedback());
  await settle();
  t.flow.continue();
  void t.flow.undo("slip");
  assert.equal(t.calls("undoRound").length, 0);
});

// ---------- a fresh instance ----------

test("a fresh flow starts clean", async () => {
  const first = await playing(2, { reveal: 0 });
  await answerNow(first, true, feedback({ xpGained: 25, combo: 3, newBadges: [badge("combo-10")] }));
  assert.equal(first.view.idx, 1);
  assert.ok(first.view.flash);

  const second = await playing(2);
  assert.equal(second.view.idx, 0);
  assert.equal(second.view.xp, 0);
  assert.equal(second.view.combo, 0);
  assert.equal(second.view.flash, null);
  assert.deepEqual(second.view.roundBadges, []);
  assert.deepEqual(second.view.results, []);
  assert.equal(second.view.answering, false);
  assert.equal(second.view.summary, null);
  // and it accepts answers, whatever state the first was left in
  await answerNow(second);
  assert.equal(second.calls("submitRound").length, 1);
  assert.notEqual(initialView(), initialView());
  assert.notEqual(initialView().roundBadges, initialView().roundBadges);
  assert.notEqual(initialView().results, initialView().results);
});

test("each answered round keeps whether it was right, for its progress dot", async () => {
  const t = await playing(3);
  await answerNow(t, true);
  t.clock.tick(5000);
  await settle();
  assert.equal(t.view.idx, 1);
  await answerNow(t, false);
  assert.deepEqual(t.view.results, ["right", "miss"]);
});

// ---------- the reveal table ----------

test("every round type has its reveal time", () => {
  assert.deepEqual(PLAY_REVEAL_MS, {
    new_word: 0,
    new_phrase: 0,
    tricky_word: 0,
    review_card: 0,
    speak: 0,
    choice: 700,
    cloze: 700,
    article: 1200,
    listen: 700,
    match: 600,
    build: 900,
    write: 1200,
    conjugation: 900,
    listen_type: 900,
  });
});

test("a choice that says its answer leaves time to hear it", () => {
  assert.equal(playRevealMs({ type: "choice", promptLang: "en" }, "normal"), SPOKEN_ANSWER_REVEAL_MS.normal);
  // the Spanish prompt was heard as the question
  assert.equal(playRevealMs({ type: "choice", promptLang: "es" }, "normal"), PLAY_REVEAL_MS.choice);
  assert.equal(playRevealMs({ type: "build" }, "normal"), PLAY_REVEAL_MS.build);
});

test("a slower voice gets longer to say the answer, and nothing else does", () => {
  for (const round of [{ type: "choice", promptLang: "en" }, { type: "article" }, { type: "write" }]) {
    const [normal, slow, slower] = ["normal", "slow", "slower"].map((pace) => playRevealMs(round, pace));
    assert.ok(normal < slow && slow < slower, `${round.type}: ${normal}, ${slow}, ${slower}`);
  }
  for (const round of [{ type: "choice", promptLang: "es" }, { type: "build" }, { type: "listen" }, { type: "new_word" }]) {
    assert.equal(playRevealMs(round, "slower"), PLAY_REVEAL_MS[round.type], round.type);
  }
});

/** A session with these rounds, on screen. */
async function inRounds(rounds, options) {
  const t = setup(options);
  void t.flow.start();
  t.open.settings[0].resolve({ definitionLang: "en", sessionLength: "standard", speechPace: "slow" });
  t.open.start[0].resolve({ sessionId: 7, kind: "quick", rounds });
  await settle();
  return t;
}

test("skipping a round sends nothing and leaves out the others of its kind", async () => {
  const t = await inRounds([speak(1), choice(2), speak(3), choice(4)]);
  t.flow.skip();
  await settle();
  assert.deepEqual(t.view.session.rounds.map((r) => r.id), [1, 2, 4]);
  assert.deepEqual([t.view.idx, t.view.results, t.view.answering], [1, ["skipped"], false]);
  assert.equal(t.open.submit.length, 0);
  assert.equal(t.view.flash, null);
  // the rounds after it go on, and are sent with their own ids
  void t.flow.answer(true);
  t.open.submit[0].resolve(feedback());
  await settle();
  t.clock.tick(700);
  void t.flow.answer(true);
  assert.deepEqual(t.log.filter(([call]) => call === "submitRound").map(([, , id]) => id), [2, 4]);
  t.open.submit[1].resolve(feedback());
  await settle();
  t.clock.tick(700);
  assert.equal(t.open.finish.length, 1);
});

test("a switched pace drops the audio that came along, and the session goes on as it was", async () => {
  const spoken = (id, type) => ({ id, type, audioBase64: "fast" });
  const t = await inRounds([spoken(1, "speak"), spoken(2, "listen"), { id: 3, type: "match", pairs: [] }, spoken(4, "speak")]);
  assert.equal(t.view.pace, "slow", "as Ajustes has it");
  t.flow.setPace("slower");
  assert.equal(t.view.pace, "slower");
  // a round that says nothing isn't given a voice
  const silent = (id, type) => ({ id, type, audioBase64: null });
  const rest = [silent(1, "speak"), silent(2, "listen"), { id: 3, type: "match", pairs: [] }];
  assert.deepEqual(t.view.session.rounds, [...rest, silent(4, "speak")]);
  assert.deepEqual([t.view.phase, t.view.idx, t.view.answering, t.view.held], ["playing", 0, false, false]);
  // nor does the old audio come back once rounds are left out
  t.flow.skip();
  assert.deepEqual(t.view.session.rounds, rest);
});

test("skipping the last round, or all there is, ends the session", async () => {
  const t = await inRounds([speak(1), speak(2)]);
  t.flow.skip();
  assert.equal(t.open.finish.length, 1);
  t.flow.skip();
  t.open.finish[0].resolve(summaryOf({ rounds: 0 }));
  await settle();
  assert.equal(t.view.phase, "done");
  assert.equal(t.open.finish.length, 1);
});

test("a round can't be skipped once it is answered, nor while it waits", async () => {
  const t = await inRounds([choice(1), choice(2)]);
  void t.flow.answer(false);
  t.flow.skip();
  t.open.submit[0].resolve(feedback());
  await settle();
  assert.equal(t.view.held, true);
  t.flow.skip();
  assert.deepEqual([t.view.idx, t.view.results, t.view.session.rounds.length], [0, ["miss"], 2]);
});

test("a skip under the exit dialog waits for it to close", async () => {
  const t = await inRounds([speak(1), choice(2)]);
  t.flow.setPaused(true);
  t.flow.skip();
  assert.equal(t.view.idx, 0);
  t.flow.setPaused(false);
  assert.equal(t.view.idx, 1);
});

test("a sentence said aloud moves on at once, and can be a session of its own", async () => {
  assert.equal(PLAY_REVEAL_MS.speak, 0);
  assert.equal(resolveKind("speaking", "quick"), "speaking");
  assert.equal(resolveKind("adults", "quick"), "adults");
  // it is never what a player gets without asking for it
  assert.equal(resolveKind(null, "adults"), "standard");
  // but not the default one
  assert.equal(resolveKind(null, "speaking"), "standard");
});
