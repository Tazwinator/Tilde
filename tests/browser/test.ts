import { cpSync, mkdtempSync } from "node:fs";
import { join } from "node:path";
import { test as base, expect, type Page } from "@playwright/test";
import { made, startTilde, type Tilde } from "./server.ts";

/** Lends this page a Tilde over a copy of this progress. */
async function over(progress: string | null, page: Page, use: (tilde: Tilde) => Promise<void>) {
  const dir = mkdtempSync(join(made().dir, "player-"));
  if (progress) cpSync(progress, dir, { recursive: true });
  const tilde = await startTilde(dir);
  await use(tilde);
  // first, or it complains that Tilde has gone
  await page.close();
  await tilde.stop();
}

/**
 * A test over a Tilde of its own, so that no test depends on what another one
 * played: `grown` has months of progress (see setup.ts), `fresh` was never
 * opened. A test fails if the page threw an error or a request went wrong,
 * whatever else it looked at.
 */
export const test = base.extend<{ grown: Tilde; fresh: Tilde; noErrors: void }>({
  grown: ({ page }, use) => over(made().grown, page, use),
  fresh: ({ page }, use) => over(null, page, use),
  noErrors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("pageerror", (e) => errors.push(String(e)));
      page.on("response", (r) => {
        if (r.status() >= 400) errors.push(`${r.status()} for ${r.url()}`);
      });
      await use();
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

/**
 * A promise that Tilde doesn't keep yet. `issue` is its number in the review
 * of December 2026. The test passes for as long as `promise` fails, so that
 * the checks stay green, and fails on the day it is kept: then take the
 * `stillBroken` away, and the test guards it from then on. Only the last step
 * goes in here; what leads up to it has to work.
 */
export async function stillBroken(issue: string, promise: () => Promise<void>) {
  try {
    await promise();
  } catch (e) {
    // what `expect` throws, and nothing else
    if (e instanceof Error && "matcherResult" in e) return;
    throw e;
  }
  throw new Error(`${issue} is mended! Take stillBroken("${issue}", …) away and keep what is in it.`);
}

export { expect };
