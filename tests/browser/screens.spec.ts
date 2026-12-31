import { readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import type { Page } from "@playwright/test";
import type { Story } from "../../src/lib/contract.ts";
import { flaws, showEnglish } from "./player.ts";
import { expect, stillBroken, test } from "./test.ts";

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

const SIZES = ["1160x780", "940x620", "768x1024", "844x390", "390x844", "320x640"];

/** What is known not to fit (see `stillBroken`). */
const KNOWN: Record<string, string> = {
  "768x1024 /": "LOOK-01",
};

/** Waits for all that a screen loads. The side screen has no heading, and only a way out. */
async function isThere(page: Page) {
  await expect(page.getByRole("heading").or(page.getByRole("button", { name: /salir$/ })).first()).toBeVisible();
  await page.waitForLoadState("networkidle");
}

for (const size of SIZES) {
  const [width, height] = size.split("x").map(Number);
  const phone = Math.min(width, height) < 700;
  test.describe(size, () => {
    test.use({ viewport: { width, height }, isMobile: phone, hasTouch: phone });

    for (const path of SCREENS) {
      test(`${path} opens and fits`, async ({ page, grown }) => {
        await page.goto(grown.url + path);
        await isThere(page);
        const fits = async () => expect(await flaws(page)).toEqual([]);
        const known = KNOWN[`${size} ${path}`];
        await (known ? stillBroken(known, fits) : fits());
        await showEnglish(page, phone ? "touch" : "mouse");
        await (known ? stillBroken(known, fits) : fits());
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
  await stillBroken("A11Y-03", async () => expect(titles.size).toBe(SCREENS.length));
});

test("the table of a verb fits a small phone", async ({ page, grown }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await page.goto(`${grown.url}/explore`);
  await page.getByRole("searchbox").fill("conocer");
  await page.getByRole("button", { name: /^conocer/ }).first().click();
  await expect(page.getByRole("heading", { name: "conocer" })).toBeVisible();
  await page.getByRole("button", { name: "condicional" }).click();
  await stillBroken("LOOK-03", async () => expect(await flaws(page)).toEqual([]));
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
  await stillBroken("SCR-05", () => expect(finish).toBeInViewport({ timeout: 1000 }));
  await finish.click();
  await expect(page.getByRole("button", { name: "Terminar" })).toHaveCount(0);
});
