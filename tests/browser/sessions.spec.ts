import type { SessionKind, SessionStart } from "../../src/lib/contract.ts";
import { player } from "./player.ts";
import { expect, test } from "./test.ts";

// Every kind of session, as it comes. TypeScript complains here if one is
// added to the contract.
const SESSIONS = Object.entries({
  quick: true,
  standard: true,
  deep: true,
  review_only: true,
  articles_phrases: true,
  tricky_words: true,
  speaking: true,
  adults: true,
  // has a screen of its own: see keys.spec.ts
  sidecar: false,
} satisfies Record<SessionKind, boolean>);

test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

for (const [kind] of SESSIONS.filter(([, here]) => here)) {
  test(`${kind}: a session is played to its end`, async ({ page, grown }) => {
    test.slow();
    const start = page.waitForResponse("**/api/session_start");
    await page.goto(`${grown.url}/play?kind=${kind}`);
    const { rounds } = (await (await start).json()) as SessionStart;
    expect(rounds.length).toBeGreaterThan(5);
    await player(page, "touch").playAll(rounds);
  });
}
