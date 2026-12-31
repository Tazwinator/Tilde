// @ts-nocheck -- no @types/node in this project; Node strips the types when running it
import assert from "node:assert/strict";
import { test } from "node:test";
import { nextPace, PACES } from "../src/lib/pace.ts";

test("pressing the 🐢 goes through every pace and back to normal", () => {
  assert.equal(PACES[0].id, "normal");
  let pace = "normal";
  const heard = PACES.map(() => (pace = nextPace(pace)));
  assert.deepEqual(heard, ["slow", "slower", "normal"]);
});
