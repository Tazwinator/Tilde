import { deal, player } from "./player.ts";
import { expect, stillBroken, test } from "./test.ts";

// What a key does when it is pressed twice, held, or meant for something
// else. rounds.spec.ts plays every kind of question by keyboard as it is
// meant to be played.

test("a shortcut of the browser answers nothing", async ({ page, grown }) => {
  const { answers } = await deal(page, grown, ["choice", "cloze"]);
  await page.goto(`${grown.url}/play?kind=standard`);
  await expect(page.locator(".round-box .grid button").first()).toBeEnabled();
  // to the first tab
  await page.keyboard.press("Control+1");
  await page.waitForTimeout(300);
  await stillBroken("PLAY-03", async () => expect(answers).toEqual([]));
});

test("a dictation can be heard again in the middle of a word", async ({ page, grown }) => {
  await deal(page, grown, ["listen_type", "choice"]);
  await page.goto(`${grown.url}/play?kind=standard`);
  const box = page.getByRole("textbox");
  await expect(box).toBeFocused();
  await page.keyboard.type("ma");
  await page.getByRole("button", { name: /^Reproducir audio/ }).click();
  await page.keyboard.type("no");
  await stillBroken("PLAY-08", () => expect(box).toHaveValue("mano", { timeout: 500 }));
});

test("Enter twice on a word doesn't hand in half a sentence", async ({ page, grown }) => {
  const { answers } = await deal(page, grown, ["build", "choice"]);
  await page.goto(`${grown.url}/play?kind=standard`);
  const words = page.locator(".round-box .flex-wrap button");
  await words.first().focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTitle("Quitar palabra")).toHaveCount(1);
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  await stillBroken("PLAY-09", async () => expect(answers).toEqual([]));
});

test("Enter on an empty dictation in the side screen is no answer", async ({ page, grown }) => {
  const { answers } = await deal(page, grown, ["listen_type", "choice"]);
  await page.goto(`${grown.url}/sidecar`);
  await expect(page.getByRole("textbox")).toBeFocused();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  await stillBroken("PLAY-07", async () => expect(answers).toEqual([]));
});

test("the grades of a review card are in sight on a phone held sideways", async ({ page, grown }) => {
  await page.setViewportSize({ width: 844, height: 390 });
  const { rounds } = await deal(page, grown, ["review_card"]);
  // as most cards have
  Object.assign(rounds[0], { exampleEs: "Los vi juntos en varias ocasiones.", exampleEn: "I saw them together several times." });
  await page.goto(`${grown.url}/play?kind=standard`);
  const robot = player(page, "mouse");
  await robot.press(robot.button("Revelar significado"));
  await expect(robot.button(/Bien/)).toBeVisible();
  await stillBroken("LOOK-05", () => expect(robot.button(/Bien/)).toBeInViewport({ ratio: 1, timeout: 1000 }));
});
