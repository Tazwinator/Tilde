import { deal, player } from "./player.ts";
import { expect, test } from "./test.ts";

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
  expect(answers).toEqual([]);
});

test("a dictation can be heard again in the middle of a word", async ({ page, grown }) => {
  await deal(page, grown, ["listen_type", "choice"]);
  await page.goto(`${grown.url}/play?kind=standard`);
  const box = page.getByRole("textbox");
  await expect(box).toBeFocused();
  await page.keyboard.type("ma");
  await page.getByRole("button", { name: /^Reproducir audio/ }).click();
  await page.keyboard.type("no");
  await expect(box).toHaveValue("mano");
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
  expect(answers).toEqual([]);
});

test("Enter on an empty dictation in the side screen is no answer", async ({ page, grown }) => {
  const { answers } = await deal(page, grown, ["listen_type", "choice"]);
  await page.goto(`${grown.url}/sidecar`);
  await expect(page.getByRole("textbox")).toBeFocused();
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  expect(answers).toEqual([]);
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
  await expect(robot.button(/Bien/)).toBeInViewport({ ratio: 1 });
});

test("a word can be written on an English keyboard: an n for an ñ is right, and the word is shown with it", async ({ page, grown }) => {
  const { rounds, answers } = await deal(page, grown, ["write", "choice"]);
  Object.assign(rounds[0], { meaning: "tomorrow; morning", hint: "m_____", answer: "mañana", sentenceEs: null, sentenceEn: null });
  await page.goto(`${grown.url}/play?kind=standard`);
  const box = page.getByRole("textbox");
  await expect(box).toBeFocused();
  await page.keyboard.type("manana");
  await page.keyboard.press("Enter");
  await expect.poll(() => answers[0]?.result.correct).toBe(true);
  await expect(page.locator(".round-box").getByText("mañana", { exact: true })).toBeVisible();
  // that can be read for as long as it takes
  await expect(page.getByRole("button", { name: /^Seguir/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(box).toHaveCount(0);
  expect(answers).toHaveLength(1);
});

test("Enter on ✕ asks whether to leave, and is no answer", async ({ page, grown }) => {
  for (const kind of ["write", "review_card", "build"] as const) {
    const { answers } = await deal(page, grown, [kind, "choice"]);
    await page.goto(`${grown.url}/play?kind=standard`);
    const box = page.getByRole("textbox");
    if (kind === "write") {
      await expect(box).toBeFocused();
      await page.keyboard.type("zzz");
    }
    await page.getByRole("button", { name: "Salir de la sesión" }).focus();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("dialog"), kind).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);
    expect(answers).toEqual([]);
    if (kind === "write") await expect(box).toHaveValue("zzz");
    // the card hasn't been turned behind it
    if (kind === "review_card") await expect(page.getByRole("button", { name: /^Revelar significado/ })).toBeVisible();
  }
});

test("in the side screen Enter goes on after a miss, and a second one answers nothing", async ({ page, grown }) => {
  const { rounds, answers } = await deal(page, grown, ["choice", "listen", "cloze"]);
  await page.goto(`${grown.url}/sidecar`);
  const { options, answerIndex } = rounds[0] as Extract<(typeof rounds)[0], { type: "choice" }>;
  await page.getByRole("button", { name: options[(answerIndex + 1) % options.length], exact: true }).click();
  const on = page.getByRole("button", { name: /^seguir/i });
  await expect(on).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(on).toHaveCount(0);
  await page.keyboard.press("Enter");
  await page.waitForTimeout(300);
  expect(answers).toHaveLength(1);
});

test("the browser's own Alt+← is no step to another word of a story", async ({ page, grown }) => {
  await page.goto(`${grown.url}/stories?id=eres-tu-hijo`);
  const word = page.getByRole("button", { name: "trabajo", exact: true }).first();
  await word.focus();
  await page.keyboard.press("ArrowLeft");
  await expect(word).not.toBeFocused();
  await page.keyboard.press("ArrowRight");
  await expect(word).toBeFocused();
  // (a pretend key does what the page does with it, and nothing of the browser's)
  const taken = await word.evaluate((e) => !e.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft", altKey: true, bubbles: true, cancelable: true })));
  expect(taken).toBe(false);
  await expect(word).toBeFocused();
});
