import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Page } from "@playwright/test";
import type { Story } from "../../src/lib/contract.ts";
import { deal, flaws, player, showEnglish } from "./player.ts";
import { expect, test } from "./test.ts";

const ROUTES = join(import.meta.dirname, "../../src/routes");

/** Screens that show something only with an address of its own. */
const WITH: Record<string, string> = {
  "/grammar/lesson": "/grammar/lesson?id=ser-estar",
};

// Every screen there is, read from the folder: a new one is looked at from its
// first day on.
const SCREENS = readdirSync(ROUTES, { recursive: true, encoding: "utf8" })
  .filter((file) => file.endsWith("+page.svelte"))
  .map((file) => `/${dirname(file)}`.replace("/.", "/"))
  // for a new player alone: see first.spec.ts
  .filter((path) => path !== "/placement")
  .map((path) => WITH[path] ?? path)
  .concat("/stories?id=eres-tu-hijo")
  .sort();

/** and whether it is for fingers */
const SIZES: Record<string, boolean> = { "1160x780": false, "940x620": false, "768x1024": true, "844x390": true, "390x844": true, "320x640": true };

/** Waits for all that a screen loads. The side screen has no heading, and only a way out. */
async function isThere(page: Page) {
  await expect(page.getByRole("heading").or(page.getByRole("button", { name: /salir$/ })).first()).toBeVisible();
  await page.waitForLoadState("networkidle");
}

for (const [size, touch] of Object.entries(SIZES)) {
  const [width, height] = size.split("x").map(Number);
  test.describe(size, () => {
    test.use({ viewport: { width, height }, isMobile: touch, hasTouch: touch });

    for (const path of SCREENS) {
      test(`${path} opens and fits`, async ({ page, grown }) => {
        await page.goto(grown.url + path);
        await isThere(page);
        expect(await flaws(page)).toEqual([]);
        await showEnglish(page, touch ? "touch" : "mouse");
        expect(await flaws(page)).toEqual([]);
      });
    }
  });
}

test("each screen has a title of its own", async ({ page, grown }) => {
  const titles = new Set<string>();
  for (const path of SCREENS) {
    await page.goto(grown.url + path);
    await isThere(page);
    titles.add(await page.title());
  }
  expect([...titles]).toHaveLength(SCREENS.length);
});

test("the table of a verb fits a small phone", async ({ page, grown }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto(`${grown.url}/explore`);
  await page.getByRole("searchbox").fill("conocer");
  await page.getByRole("button", { name: /^conocer/ }).first().click();
  await expect(page.getByRole("heading", { name: "conocer" })).toBeVisible();
  await page.getByRole("button", { name: "condicional" }).click();
  expect(await flaws(page)).toEqual([]);
});

test("a story can be read to its end", async ({ page, grown }) => {
  await page.setViewportSize({ width: 1160, height: 780 });
  const { questions } = await grown.call<Story>("story_get", { id: "eres-tu-hijo" });
  await page.goto(`${grown.url}/stories?id=eres-tu-hijo`);
  await page.evaluate(() => document.fonts.ready);
  for (const { options, answerIndex } of questions) {
    // where a reader is by then: at the end of the page
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight));
    await page.getByRole("button", { name: options[answerIndex].es, exact: true }).click();
  }
  const finish = page.getByRole("button", { name: "Terminar" });
  await expect(finish).toBeInViewport({ ratio: 1 });
  await expect(finish).toBeFocused();
  await finish.click();
  await expect(page.getByRole("button", { name: "Terminar" })).toHaveCount(0);
});

test("with the browser's letters set large, all of the nav can be reached", async ({ page, grown }) => {
  await page.setViewportSize({ width: 1160, height: 780 });
  const browser = await page.context().newCDPSession(page);
  // what "Very large" is in Chromium's settings
  await browser.send("Page.setFontSizes", { fontSizes: { standard: 24, fixed: 20 } });
  await page.goto(grown.url);
  await isThere(page);
  const last = page.getByRole("navigation").getByRole("link", { name: "Ajustes" });
  await last.scrollIntoViewIfNeeded();
  await expect(last).toBeInViewport({ ratio: 1 });
  expect(await flaws(page)).toEqual([]);
});

test("a new search begins at the top of its list", async ({ page, grown }) => {
  await page.setViewportSize({ width: 1160, height: 780 });
  await page.goto(`${grown.url}/explore`);
  // far down the first list
  await page.locator("main button").nth(40).scrollIntoViewIfNeeded();
  await page.getByRole("searchbox").fill("con");
  const first = page.getByRole("button", { name: /^con\b/ }).first();
  await expect(first).toBeInViewport({ ratio: 1 });
});

test("praise covers nothing of the next question", async ({ page, grown }) => {
  for (const [width, height] of [[1160, 780], [940, 620], [360, 640]]) {
    await page.setViewportSize({ width, height });
    const { rounds } = await deal(page, grown, ["choice", "listen_type"]);
    await page.goto(`${grown.url}/play?kind=standard`);
    const robot = player(page, "mouse");
    await robot.answer(rounds[0] as never, true);
    const pill = page.locator('.anim-pop[role="status"]');
    await expect(page.getByRole("textbox")).toBeVisible();
    await expect(pill).toBeVisible();
    await expect(async () => {
      const at = (await pill.boundingBox({ timeout: 100 }))!;
      for (const control of await page.locator(".round-box button, .round-box input, .round-box textarea").all()) {
        const { x, y, width: w, height: h } = (await control.boundingBox())!;
        const apart = at.x + at.width <= x || x + w <= at.x || at.y + at.height <= y || y + h <= at.y;
        expect(apart, `${await control.textContent()} at ${width}x${height}`).toBe(true);
      }
    }).toPass({ timeout: 1000 });
  }
});
