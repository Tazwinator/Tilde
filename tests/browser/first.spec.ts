import type { Page } from "@playwright/test";
import type { PlacementItem, PlacementQuiz, PlacementResult, SessionStart } from "../../src/lib/contract.ts";
import { flaws, player, showEnglish } from "./player.ts";
import { expect, test } from "./test.ts";

// The first five minutes of a new player: the placement quiz, Inicio, and a
// first session, with nothing arranged for them. And the quiz once more, for
// somebody who has played for long.

/** Takes the placement quiz, knowing the first few words, up to its result. */
async function takeTheQuiz(page: Page, robot: ReturnType<typeof player>, known: number): Promise<PlacementResult> {
  const start = page.waitForResponse("**/api/placement_start");
  await robot.press(robot.button(/^¡Vamos!/));
  const { items, stopAfterMisses } = (await (await start).json()) as PlacementQuiz;
  const answer = async (item: PlacementItem, i: number) => {
    await expect(page.getByRole("heading", { name: item.lemma, exact: true })).toBeVisible();
    expect(await flaws(page)).toEqual([]);
    // says so when they don't know one
    await robot.press(i < known ? robot.button(item.options[item.answerIndex]) : robot.button("No lo sé"));
  };
  // after three in a row it stops: nobody is asked twelve more they don't know
  const last = known + stopAfterMisses - 1;
  for (const [i, item] of items.slice(0, last).entries()) await answer(item, i);
  // from here on: the quiz takes longer than an answer from Tilde may
  const result = page.waitForResponse("**/api/placement_submit");
  await answer(items[last], last);
  await expect(robot.button(/^¡Empezamos!/)).toBeVisible();
  expect(await flaws(page)).toEqual([]);
  return (await result).json();
}

for (const { by, width, height } of [
  { by: "mouse", width: 1160, height: 780 },
  { by: "keys", width: 1160, height: 780 },
  { by: "touch", width: 390, height: 844 },
] as const) {
  test.describe(`by ${by}`, () => {
    test.use({ viewport: { width, height }, hasTouch: by === "touch", isMobile: by === "touch" });

    test("a new player is placed, and plays", async ({ page, fresh }) => {
      const robot = player(page, by);
      await page.goto(fresh.url);
      const placed = await takeTheQuiz(page, robot, 6);
      expect(placed.wordsMarkedKnown).toBeGreaterThan(20);
      await expect(page.getByText(`${placed.wordsMarkedKnown} palabras`)).toBeVisible();
      await robot.press(robot.button(/^¡Empezamos!/));

      const start = page.waitForResponse("**/api/session_start");
      await robot.press(robot.button(/Sesión rápida/));
      const { rounds } = (await (await start).json()) as SessionStart;
      expect(rounds.length).toBeGreaterThan(5);
      await robot.playAll(rounds);
      await robot.press(robot.button(/Inicio/));
      await expect(robot.button(/Sesión rápida/)).toBeVisible();
    });

    test("the quiz can be taken again, and gives back what it took for known", async ({ page, grown }) => {
      const robot = player(page, by);
      await page.goto(`${grown.url}/settings`);
      await robot.press(page.getByRole("link", { name: /^Repetir las preguntas/ }));
      await expect(robot.button(/^Lo dejo como está/)).toBeVisible();
      expect(await flaws(page)).toEqual([]);
      const placed = await takeTheQuiz(page, robot, 6);
      expect(placed.wordsNewAgain).toBeGreaterThan(500);
      await expect(page.getByText(`Otras ${placed.wordsNewAgain} vuelven a ser nuevas`)).toBeVisible();
      await showEnglish(page, by);
      expect(await flaws(page)).toEqual([]);
      await robot.press(robot.button(/^¡Empezamos!/));
      await expect(robot.button(/Sesión rápida/)).toBeVisible();
    });
  });
}
