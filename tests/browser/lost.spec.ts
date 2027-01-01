import { readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page, Route } from "@playwright/test";
import type { BackupFolder, BackupInfo, Profile, Round, RoundFeedback, RoundResult, SessionStart, SessionSummary } from "../../src/lib/contract.ts";
import { UNREACHABLE } from "../../src/lib/errors.ts";
import { asks, flaws, player, showEnglish } from "./player.ts";
import type { Tilde } from "./server.ts";
import { expect, test } from "./test.ts";

// Connections that come and go, a Tilde that restarts in the middle of it,
// and progress that has to be put back. Nothing that was answered may be
// lost, or counted twice, and if it is lost the screen has to say so.

const WAITING = "[data-unsent]";
const xp = async (tilde: Tilde) => (await tilde.call<Profile>("profile_get")).xp;

async function startSession(page: Page, tilde: Tilde, path = "/play?kind=quick"): Promise<SessionStart> {
  const start = page.waitForResponse("**/api/session_start");
  await page.goto(tilde.url + path);
  return (await (await start).json()) as SessionStart;
}

/** Answers the first of these rounds, right, until the next one is there. */
async function playSome(page: Page, rounds: Round[]) {
  for (const round of rounds) {
    const box = await page.locator(".round-box > *").elementHandle();
    await player(page, "touch").answer(round, true);
    await box!.waitForElementState("hidden");
  }
}

const gone = (route: Route) => route.abort("connectionfailed");
/** Tilde gets the message, and its answer is lost on the way back. */
async function unheard(route: Route) {
  await route.fetch();
  await gone(route);
}

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });

  test("a session over a bad connection counts like any other, and every answer once", async ({ page, grown }) => {
    test.slow();
    const before = await xp(grown);
    const { rounds } = await startSession(page, grown);

    const given = new Map<number, RoundResult>();
    const brought = new Map<number, RoundFeedback>();
    const fates = [gone, unheard, null, unheard, gone, gone, null, null];
    let n = 0;
    await page.route("**/api/round_submit", async (route) => {
      const { roundId, result } = route.request().postDataJSON() as { roundId: number; result: RoundResult };
      // sent again, it is the same answer
      expect(given.get(roundId) ?? result).toEqual(result);
      given.set(roundId, result);
      const fate = fates[n++ % fates.length];
      if (fate) return fate(route);
      const response = await route.fetch();
      brought.set(roundId, (await response.json()) as RoundFeedback);
      await route.fulfill({ response });
    });
    // and its end isn't heard the first time either
    let summary: SessionSummary | null = null;
    let finishes = 0;
    await page.route("**/api/session_finish", async (route) => {
      if (finishes++ === 0) return unheard(route);
      const response = await route.fetch();
      summary = (await response.json()) as SessionSummary;
      await route.fulfill({ response });
    });

    // Each time something is lost there is a pause before the next try, and a
    // quick player is done long before the last of them.
    await player(page, "touch").playAll(rounds, 45_000);
    await expect(page.locator(WAITING)).toHaveCount(0);

    expect([...given.keys()]).toEqual(rounds.map((round) => round.id));
    const asked = rounds.filter(asks);
    expect(summary!.rounds).toBe(asked.length);
    expect(summary!.correct).toBe(asked.filter((round) => given.get(round.id)!.correct).length);
    const earned = [...brought.values()].reduce((sum, { xpGained }) => sum + xpGained, 0);
    expect(summary!.xp).toBe(earned);
    expect(await xp(grown)).toBe(before + earned);
  });

  test("without a connection the game goes on, and its end waits for it", async ({ page, grown }) => {
    test.slow();
    const before = await xp(grown);
    const { rounds } = await startSession(page, grown);
    await page.route(/api\/(round_submit|session_finish)$/, gone);
    await playSome(page, rounds.slice(0, 2));
    const strip = page.locator(WAITING);
    await expect(strip).toContainText("2 respuestas sin guardar. No se puede conectar con Tilde.");
    expect(await flaws(page)).toEqual([]);
    await showEnglish(page, "touch");
    await expect(strip).toContainText("2 answers not saved yet. Can't connect to Tilde.");
    expect(await flaws(page)).toEqual([]);
    await playSome(page, rounds.slice(2));

    await expect(page.getByRole("heading", { name: "Guardando tu sesión…" })).toBeVisible();
    await expect(strip).toContainText(`${rounds.length} respuestas sin guardar.`);
    await showEnglish(page, "touch");
    expect(await flaws(page)).toEqual([]);
    expect(await xp(grown)).toBe(before);

    await page.unroute(/api\/(round_submit|session_finish)$/);
    await page.getByRole("main").getByRole("button", { name: /^🔁 Reintentar/ }).tap();
    await expect(page.getByRole("heading", { name: "¡Sesión completada!" })).toBeVisible();
    await expect(strip).toHaveCount(0);
    expect(await xp(grown)).toBeGreaterThan(before);
  });

  test("what didn't arrive before the page was closed gets there the next time", async ({ page, grown }) => {
    const before = await xp(grown);
    const { rounds } = await startSession(page, grown);
    await page.route("**/api/round_submit", gone);
    const first = rounds.slice(0, rounds.findIndex(asks) + 1);
    await playSome(page, first);
    await expect(page.locator(WAITING)).toBeVisible();
    // a second failure, or the last request would be cut off by the page that goes
    await page.waitForEvent("requestfailed");
    await page.unroute("**/api/round_submit");
    await page.goto(grown.url);
    await expect.poll(() => xp(grown)).toBeGreaterThan(before);
    await expect.poll(() => page.evaluate(() => Object.keys(localStorage).filter((key) => key.startsWith("tilde-unsent")))).toEqual([]);
  });

  test.describe("over a Tilde that restarts", () => {
    test.use({ expected: ["422 round_submit", UNREACHABLE] });

    test("a session that is cut off ends there, and says what was lost", async ({ page, grown }) => {
      const before = await xp(grown);
      const { rounds } = await startSession(page, grown, "/play?kind=standard");
      const first = rounds.slice(0, rounds.findIndex(asks) + 1);
      await playSome(page, first);
      const saved = await xp(grown);
      expect(saved).toBeGreaterThan(before);

      await grown.stop();
      await playSome(page, rounds.slice(first.length, first.length + 2));
      await expect(page.locator(WAITING)).toContainText("2 respuestas sin guardar.");
      await grown.start();
      await expect(page.getByRole("heading", { name: "Esta sesión se ha cortado" })).toBeVisible({ timeout: 20_000 });
      const main = page.getByRole("main");
      await expect(main).toContainText("Tus últimas 2 respuestas no se han podido guardar. Las demás sí.");
      await showEnglish(page, "touch");
      expect(await flaws(page)).toEqual([]);
      expect(await xp(grown)).toBe(saved);

      // and the way on is a new session
      const start = page.waitForResponse("**/api/session_start");
      await main.getByRole("button", { name: /^🔁 Otra/ }).tap();
      const again = (await (await start).json()) as SessionStart;
      await playSome(page, again.rounds.slice(0, 1));
      await expect(page.locator(WAITING)).toHaveCount(0);
    });
  });

  test("a damaged progress file is put right, and the player is told", async ({ page, grown }) => {
    const { sessionId, rounds } = await grown.call<SessionStart>("session_start", { kind: "quick", canRecord: false });
    await grown.call("round_submit", { sessionId, roundId: rounds[0].id, result: { roundIndex: 0, correct: true, durationMs: 1000 } });
    await grown.call("session_finish", { sessionId });
    const before = await xp(grown);
    await grown.stop();
    for (const file of readdirSync(grown.dir)) if (file.startsWith("tilde_user.db")) writeFileSync(join(grown.dir, file), "ruido ".repeat(5000));
    await grown.start();

    await page.goto(grown.url);
    const dialog = page.getByRole("dialog", { name: "Tu progreso estaba dañado" });
    await expect(dialog).toContainText("Hemos recuperado tu copia de seguridad del");
    await showEnglish(page, "touch");
    expect(await flaws(page)).toEqual([]);
    expect(await xp(grown)).toBe(before);
    // put away without a button it comes back
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await page.reload();
    await dialog.getByRole("button", { name: /^Entendido/ }).tap();
    await expect(dialog).toHaveCount(0);
    await page.reload();
    await page.waitForLoadState("networkidle");
    await expect(dialog).toHaveCount(0);
  });
});

test.describe("in Ajustes", () => {
  test.use({ viewport: { width: 1160, height: 780 } });
  const over = (page: Page, text: string) => page.getByRole("status").filter({ hasText: text });

  test("a backup brings back what was there when it was made", async ({ page, grown }) => {
    const before = await xp(grown);
    await page.goto(`${grown.url}/settings`);
    const exported = page.waitForResponse("**/api/backup_export");
    await page.getByRole("button", { name: /Exportar ahora/ }).click();
    await exported;
    // played on, and then back to before that
    const { sessionId, rounds } = await grown.call<SessionStart>("session_start", { kind: "quick", canRecord: false });
    const roundIndex = rounds.findIndex(asks);
    await grown.call("round_submit", { sessionId, roundId: rounds[roundIndex].id, result: { roundIndex, correct: true, durationMs: 1000 } });
    expect(await xp(grown)).toBeGreaterThan(before);

    // it takes a moment: the screen says so, and can't be used meanwhile
    await page.route("**/api/backup_restore", async (route) => {
      await page.waitForTimeout(500);
      await route.continue();
    });
    await page.getByRole("button", { name: "Restaurar", exact: true }).first().click();
    await page.getByRole("dialog").getByRole("button", { name: "Restaurar", exact: true }).click();
    await expect(over(page, "Restaurando…")).toBeVisible();
    await page.waitForURL(grown.url);
    expect(await xp(grown)).toBe(before);
  });

  test("a double tap doesn't go through both questions of starting over", async ({ page, grown }) => {
    await page.goto(`${grown.url}/settings`);
    await page.getByRole("button", { name: /^Reiniciar progreso/ }).click();
    // where the second tap lands, before anybody could have read the second question
    await page.getByRole("button", { name: /^Sí, confirmo/ }).evaluate(async (yes: HTMLElement) => {
      yes.click();
      await new Promise(requestAnimationFrame);
      [...document.querySelectorAll("button")].find((b) => b.textContent?.includes("Borrar todo"))!.click();
    });
    const last = page.getByRole("button", { name: /^Borrar todo/ });
    await expect(last).toBeVisible();
    expect(await xp(grown)).toBeGreaterThan(0);
    await last.click();
    await expect(over(page, "Empezando de cero…")).toBeVisible();
    expect(await xp(grown)).toBe(0);
    await page.waitForURL(/placement/);
  });

  test("it says whose each backup is, and what is wrong with the folder", async ({ page, grown }) => {
    const real = await grown.call<BackupFolder>("backup_folder");
    const at = 1_800_000_000;
    const backup = (over: Partial<BackupInfo>): BackupInfo => ({
      path: `/x/${JSON.stringify(over).length}.zip`, name: "x.zip", kind: "auto", createdAt: at, sizeBytes: 1000, from: "this", computer: null, words: 1, damaged: false, ...over,
    });
    const folder: BackupFolder = {
      ...real,
      unreachable: "No se encuentra la carpeta de copias. ¿Está conectado el disco?",
      lastError: { message: "No queda espacio en el disco para hacer la copia.", at, elsewhere: true },
      backups: [
        backup({}),
        backup({ from: "other", computer: "portátil-de-la-habitación-de-invitados-del-segundo-piso", words: 1234 }),
        backup({ from: "other", words: null }),
        backup({ from: "unknown", words: null, kind: "before-update" }),
        backup({ damaged: true, words: null, kind: "before-restore" }),
      ],
    };
    await page.route("**/api/backup_folder", (route) => route.fulfill({ json: folder }));
    await page.goto(`${grown.url}/settings`);
    for (const [width, height] of [[1160, 780], [320, 640]]) {
      await page.setViewportSize({ width, height });
      await expect(page.getByText("1234 palabras")).toBeVisible();
      await expect(page.getByText("La última copia automática está en la carpeta de Tilde")).toBeVisible();
      await showEnglish(page);
      expect(await flaws(page)).toEqual([]);
      // a damaged one can be kept, and not put back
      await expect(page.getByRole("button", { name: /^Restaurar\b(?! desde)/ })).toHaveCount(4);
    }
    await page.getByRole("button", { name: /^Restaurar\b(?! desde)/ }).nth(1).click();
    await expect(page.getByRole("dialog")).toContainText("Es el progreso de otro ordenador (portátil-de-la-habitación");
    await showEnglish(page);
    expect(await flaws(page)).toEqual([]);
  });
});
