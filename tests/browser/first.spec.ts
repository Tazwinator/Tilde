import type { PlacementItem, SessionStart } from "../../src/lib/contract.ts";
import { asks, player, flaws } from "./player.ts";
import { expect, test } from "./test.ts";

// The first five minutes of a new player: the placement quiz, Inicio, and a
// first session, with nothing arranged for them.

for (const { by, width, height } of [
  { by: "mouse", width: 1160, height: 780 },
  { by: "touch", width: 390, height: 844 },
] as const) {
  test.describe(`by ${by}`, () => {
    test.use({ viewport: { width, height }, hasTouch: by === "touch", isMobile: by === "touch" });

    test("a new player is placed, and plays", async ({ page, fresh }) => {
      const robot = player(page, by);
      await page.goto(fresh.url);
      const quiz = page.waitForResponse("**/api/placement_start");
      await robot.press(robot.button(/^¡Vamos!/));
      const items = (await (await quiz).json()) as PlacementItem[];
      for (const [i, item] of items.entries()) {
        await expect(page.getByRole("heading", { name: item.lemma, exact: true })).toBeVisible();
        expect(await flaws(page)).toEqual([]);
        // knows the first three, and says so when they don't
        await robot.press(i < 3 ? robot.button(item.options[item.answerIndex]) : robot.button("No lo sé"));
      }
      await robot.press(robot.button(/^¡Empezamos!/));

      const start = page.waitForResponse("**/api/session_start");
      await robot.press(robot.button(/Sesión rápida/));
      const { rounds } = (await (await start).json()) as SessionStart;
      expect(rounds.length).toBeGreaterThan(5);
      for (const [i, round] of rounds.entries()) {
        const box = await page.locator(".round-box > *").elementHandle();
        const right = i % 4 < 3 || !asks(round);
        await robot.answer(round, right);
        if (!right) await robot.goOn();
        await box!.waitForElementState("hidden");
      }
      await expect(page.getByRole("heading", { name: "¡Sesión completada!" })).toBeVisible();
      await robot.press(robot.button(/Inicio/));
      await expect(robot.button(/Sesión rápida/)).toBeVisible();
    });
  });
}
