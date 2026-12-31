import type { Round, SaidWord } from "../../src/lib/contract.ts";
import { deal, flaws, player, showEnglish, type By } from "./player.ts";
import { expect, test } from "./test.ts";

// What Tilde says it understood of a sentence said aloud. The recogniser is
// too large to have here, so these pages are told what it would have said;
// deploy/test.sh listens with the real one.

const PLAYERS: { by: By; on: string; width: number; height: number }[] = [
  { by: "touch", on: "a small phone", width: 320, height: 640 },
  { by: "keys", on: "the smallest window", width: 940, height: 620 },
];

for (const { by, on, width, height } of PLAYERS) {
  test.describe(`by ${by} on ${on}`, () => {
    test.use({ viewport: { width, height }, hasTouch: by === "touch", isMobile: by === "touch" });

    test("what was understood is shown, and what wasn't says so when asked", async ({ page, grown }) => {
      const { rounds, answers } = await deal(page, grown, ["speak"]);
      const { sentenceEs } = rounds[0] as Extract<Round, { type: "speak" }>;
      const words: SaidWord[] = sentenceEs.split(" ").map((text, i) => ({ text, understood: i > 0, instead: i > 0 ? null : "zzz" }));
      // the first time it fails, and then it understands all but one word
      const heard = [null, words];
      await page.route("**/api/hearing_wake", (route) => route.fulfill({ json: true }));
      await page.route("**/api/hearing_listen", (route) => route.fulfill({ json: heard.shift() }));
      const robot = player(page, by);
      const box = page.locator(".round-box").getByRole("status");
      await page.goto(`${grown.url}/play?kind=speaking`);

      await robot.press(robot.button(/^Grabar/));
      await robot.speakUp();
      await expect(box).toContainText("no he podido escucharte");
      if (by === "touch") await showEnglish(page, by);
      expect(await flaws(page)).toEqual([]);

      await robot.press(robot.button(/^🎙️ Otra vez/));
      await robot.speakUp();
      await expect(box).toContainText("He entendido lo verde");
      expect(await flaws(page)).toEqual([]);
      const missed = box.getByRole("button");
      await expect(missed).toHaveText([words[0].text]);
      await robot.press(missed);
      await expect(box).toContainText("he oído «zzz»");
      expect(await flaws(page)).toEqual([]);
      // nothing of it is an answer, and it is no mark
      expect(answers).toEqual([]);
      await robot.press(robot.button(/^Seguir/));
      await expect.poll(() => answers).toMatchObject([{ kind: "speak", result: { correct: true } }]);
    });
  });
}
