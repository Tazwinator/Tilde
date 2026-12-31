import type { Kind, By } from "./player.ts";
import { asks, deal, flaws, player, showEnglish } from "./player.ts";
import { expect, stillBroken, test } from "./test.ts";

// Every kind of question there is. TypeScript complains here and in player.ts
// if one is added to the contract and the robot can't play it.
const KINDS = Object.keys({
  new_word: 1,
  new_phrase: 1,
  tricky_word: 1,
  choice: 1,
  article: 1,
  match: 1,
  listen: 1,
  listen_type: 1,
  build: 1,
  cloze: 1,
  write: 1,
  conjugation: 1,
  review_card: 1,
  speak: 1,
} satisfies Record<Kind, 1>) as Kind[];

const PLAYERS: { by: By; on: string; width: number; height: number }[] = [
  { by: "mouse", on: "a computer", width: 1160, height: 780 },
  { by: "keys", on: "the smallest window", width: 940, height: 620 },
  { by: "touch", on: "a phone", width: 390, height: 844 },
];

for (const { by, on, width, height } of PLAYERS) {
  test.describe(`by ${by} on ${on}`, () => {
    test.use({ viewport: { width, height }, hasTouch: by === "touch", isMobile: by === "touch" });

    for (const right of [true, false]) {
      test(`every kind of question, ${right ? "right" : "wrong"}`, async ({ page, grown }) => {
        const { rounds, answers } = await deal(page, grown, KINDS);
        const robot = player(page, by);
        await page.goto(`${grown.url}/play?kind=standard`);

        for (const round of rounds) {
          await test.step(round.type, async () => {
            const box = await page.locator(".round-box > *").elementHandle();
            expect(await flaws(page)).toEqual([]);
            // by hand: on the keyboard, the box to type in would lose the focus
            if (by !== "keys") {
              await showEnglish(page, by);
              expect(await flaws(page)).toEqual([]);
            }
            const before = answers.length;
            await robot.answer(round, right);
            if (round.type !== "speak" || right) {
              // sent once, as what it was
              await expect.poll(() => answers.length).toBe(before + 1);
              expect(answers[before]).toMatchObject({ kind: round.type, result: { correct: right || !asks(round) } });
            }
            if (!right && asks(round)) {
              // a miss waits, and the way on is in sight
              await expect(robot.button(/^Seguir/)).toBeInViewport({ ratio: 1 });
              expect(await flaws(page)).toEqual([]);
              await robot.goOn();
            }
            await box!.waitForElementState("hidden");
          });
        }

        await expect(page.getByRole("heading", { name: "¡Sesión completada!" })).toBeVisible();
        expect(answers).toHaveLength(right ? KINDS.length : KINDS.length - 1);
        await expect(robot.button(/Otra/)).toBeInViewport({ ratio: 1 });
      });
    }
  });
}
