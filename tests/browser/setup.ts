import { chmodSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { Profile, PlacementQuiz, PlacementResult, Round, SessionStart, TenseList } from "../../src/lib/contract.ts";
import { wav } from "../../src/lib/voice.ts";
import { made, startTilde, type Tilde } from "./server.ts";

/** A voice that says "beep", so that rounds with sound are asked. */
function makeVoice(dir: string) {
  mkdirSync(dir);
  const beep = Float32Array.from({ length: 22_050 / 5 }, (_, i) => 0.2 * Math.sin(i / 8));
  writeFileSync(join(dir, "beep.wav"), Buffer.from(wav(beep)));
  // as tts.rs calls it: -v es -s 150 --stdin -w FILE
  writeFileSync(join(dir, "espeak-ng"), `#!/bin/sh\nshift 6\ncp "${join(dir, "beep.wav")}" "$1"\n`);
  chmodSync(join(dir, "espeak-ng"), 0o755);
}

/** Plays a session without a screen. One word in four is missed every time. */
async function playUnseen(tilde: Tilde) {
  const { sessionId, rounds } = await tilde.call<SessionStart>("session_start", { kind: "standard", canRecord: false });
  const missed = (round: Round) => "wordId" in round && round.wordId % 4 === 0;
  for (const [roundIndex, round] of rounds.entries()) {
    const correct = round.type.startsWith("new_") || !missed(round);
    const result = { roundIndex, correct, durationMs: 4000, quality: round.type === "review_card" ? (correct ? 3 : 1) : null };
    await tilde.call("round_submit", { sessionId, roundId: round.id, result });
  }
  await tilde.call("session_finish", { sessionId });
}

/**
 * Progress to play with, made by Tilde itself, so that it is never older than
 * the tables it is kept in: placed high, every tense open, some words that
 * keep being missed, a few of the player's own, and reviews waiting after some
 * days away.
 */
async function makeGrown(dir: string) {
  mkdirSync(dir);
  const tilde = await startTilde(dir);
  const { items } = await tilde.call<PlacementQuiz>("placement_start");
  const answers = items.map((item) => ({ wordId: item.wordId, correct: true }));
  const placed = await tilde.call<PlacementResult>("placement_submit", { answers, again: false });
  if (placed.wordsMarkedKnown < 500) throw new Error(`only ${placed.wordsMarkedKnown} words to play with`);
  for (const { key } of (await tilde.call<TenseList>("tenses_list")).tenses) await tilde.call("tense_open", { key, open: true });
  // until enough words have been missed twice, which is a matter of luck
  const stillEasy = async () => (await tilde.call<Profile>("profile_get")).trickyWords < 3;
  for (let i = 0; i < 4 || (await stillEasy()); i++) {
    if (i === 40) throw new Error("no word has been missed twice in 40 sessions");
    await playUnseen(tilde);
  }
  await tilde.call("own_add_text", { es: "¡Qué va!", en: "No way!" });
  await tilde.call("srt_import", { title: "Una película", text: "No quiero ir a la escuela hoy.\n\n¿Dónde está la casa de tu madre?\n" });
  await tilde.stop();
  // a week and a day later: words are waiting, but not so many that no new ones come
  const progress = new DatabaseSync(join(dir, "tilde_user.db"));
  const times = progress.prepare(`SELECT t.name AS tbl, c.name AS col FROM sqlite_schema t, pragma_table_info(t.name) c
    WHERE t.type = 'table' AND (c.name = 'ts' OR c.name GLOB '*_ts')`);
  for (const { tbl, col } of times.all()) progress.exec(`UPDATE "${tbl}" SET "${col}" = "${col}" - 8 * 86400`);
  progress.exec("UPDATE items SET due_ts = 0");
  // some of those are words that they know well, which are asked in harder ways
  progress.exec("UPDATE cards SET due_ts = last_review_ts + 86400 WHERE word_id IN (SELECT word_id FROM cards WHERE word_id NOT IN (SELECT word_id FROM reviews) ORDER BY word_id % 97 LIMIT 24)");
  progress.close();
}

export default async function setup() {
  const dir = mkdtempSync(join(tmpdir(), "tilde-browser-"));
  process.env.TILDE_BROWSER_TESTS = dir;
  makeVoice(made().voice);
  await makeGrown(made().grown);
  return () => rmSync(dir, { recursive: true, force: true });
}
