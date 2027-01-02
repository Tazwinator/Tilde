import { atRest, deal, flaws, player } from "./player.ts";
import type { Round, Story } from "../../src/lib/contract.ts";
import type { Page } from "@playwright/test";
import { expect, test } from "./test.ts";

// What only somebody with a phone or a tablet runs into: a keyboard that
// covers half the screen, no Esc, and a thumb that goes Back.

const PHONE = { viewport: { width: 360, height: 640 }, hasTouch: true, isMobile: true };
const TABLET = { viewport: { width: 768, height: 1024 }, hasTouch: true, isMobile: true };
const SIDEWAYS = { viewport: { width: 740, height: 360 }, hasTouch: true, isMobile: true };

test.describe("on a phone", () => {
  test.use(PHONE);

  test("the letters leave the cursor and the keyboard where they are", async ({ page, grown }) => {
    const { rounds, answers } = await deal(page, grown, ["write"]);
    Object.assign(rounds[0], { meaning: "tomorrow; morning", hint: "m_____", answer: "mañana", sentenceEs: null, sentenceEn: null });
    await page.goto(`${grown.url}/play?kind=standard`);
    const robot = player(page, "touch");
    const box = page.getByRole("textbox");
    await expect(box).toBeFocused();
    await page.keyboard.type("maana");
    for (let i = 0; i < 3; i++) await page.keyboard.press("ArrowLeft");
    await robot.button("ñ").tap();
    await expect(box).toBeFocused();
    await expect(box).toHaveValue("mañana");
    // it goes on where the letter was put in
    await page.keyboard.type("x");
    await expect(box).toHaveValue("mañxana");
    await page.keyboard.press("Backspace");
    await robot.button(/^Comprobar/).tap();
    await expect.poll(() => answers[0]?.result.correct).toBe(true);
    // the keyboard goes, and what is said about the answer can be read
    await expect(box).not.toBeFocused();
  });

  test("question, box and letters fit above the keyboard", async ({ page, grown }) => {
    const { rounds } = await deal(page, grown, ["write", "conjugation", "listen_type"]);
    await page.goto(`${grown.url}/play?kind=standard`);
    const robot = player(page, "touch");
    for (const round of rounds) {
      await expect(page.getByRole("textbox")).toBeFocused();
      await atRest(page);
      // a question of ordinary length, and what a phone's keyboard leaves of 640 px
      if (round.type !== "write") expect((await robot.button("ü").boundingBox())!.y + 44).toBeLessThan(400);
      await robot.answer(round as never, false);
      await robot.goOn();
      await expect(robot.button(/^Seguir/)).toHaveCount(0);
    }
  });

  test("a long dictation is all to be seen, while it is typed and after a miss", async ({ page, grown }) => {
    const long = "Mañana por la mañana nos vemos en la estación.";
    for (const screen of ["/play?kind=standard", "/sidecar"]) {
      await deal(page, grown, ["listen_type"]);
      await page.goto(grown.url + screen);
      const box = page.getByRole("textbox");
      await expect(box).toBeFocused();
      await page.keyboard.type(long);
      const hidden = () => box.evaluate((e) => [e.scrollWidth - e.clientWidth, e.scrollHeight - e.clientHeight]);
      expect(await hidden()).toEqual([0, 0]);
      await page.getByRole("button", { name: /^comprobar/i }).tap();
      await expect(page.getByRole("button", { name: /^seguir/i })).toBeInViewport({ ratio: 1 });
      await expect(box).toHaveValue(long);
      expect(await hidden()).toEqual([0, 0]);
    }
  });

  test("Back closes the menu and a word's panel, and leaves the page after that", async ({ page, grown }) => {
    const more = page.getByRole("navigation").getByRole("button", { name: "Más" });
    const settings = page.getByRole("link", { name: "Ajustes" });
    const panel = page.getByRole("region", { name: "Qué significa" });
    await page.goto(`${grown.url}/words`);
    await more.tap();
    await page.getByRole("link", { name: "Historias" }).tap();
    await page.getByRole("listitem", { name: "¿Eres tú, hijo?" }).getByRole("button", { name: /^(Leer|Abrir)/ }).tap();
    await page.getByRole("button", { name: "casa", exact: true }).first().tap();
    await expect(panel).toBeVisible();
    await more.tap();
    // all of the menu is in front of the panel
    for (const name of ["Gramática", "Historias", "Vida real", "Estadísticas", "Ajustes"]) {
      await page.getByRole("link", { name, exact: true }).tap({ trial: true });
    }
    const back = () => page.evaluate(() => history.back());
    await back();
    await expect(settings).toBeHidden();
    await expect(panel).toBeVisible();
    await back();
    await expect(panel).toBeHidden();
    await expect(page).toHaveURL(/eres-tu-hijo$/);
    await back();
    await expect(page).toHaveURL(/stories$/);
  });

  test("Back in a session asks first, and never starts another one", async ({ page, grown }) => {
    const { rounds } = await deal(page, grown, ["choice", "article", "cloze"]);
    await page.goto(grown.url);
    const robot = player(page, "touch");
    await robot.button(/^⚡|Sesión rápida/).first().tap();
    const dialog = page.getByRole("dialog");
    const back = () => page.evaluate(() => history.back());
    await expect(page.locator(".round-box")).toBeVisible();
    await robot.answer(rounds[0] as never, false);
    await back();
    await expect(dialog).toBeVisible();
    // once more closes the question, like any other dialog
    await back();
    await expect(dialog).toBeHidden();
    await expect(page).toHaveURL(/play/);
    await robot.goOn();
    await back();
    await dialog.getByRole("button", { name: "Salir" }).tap();
    await expect(robot.button(/Sesión rápida/)).toBeVisible();

    // out by the ✕: on the way back from Inicio there is no session
    await robot.button(/Sesión rápida/).tap();
    await expect(page.locator(".round-box")).toBeVisible();
    await robot.button("Salir de la sesión").tap();
    await dialog.getByRole("button", { name: "Salir" }).tap();
    await expect(robot.button(/Sesión rápida/)).toBeVisible();
    await back();
    await page.waitForTimeout(300);
    expect(page.url()).not.toContain("/play");
  });

  test("the placement quiz and a story's questions ask before they are thrown away", async ({ page, grown }) => {
    const dialog = page.getByRole("dialog");
    const back = () => page.evaluate(() => history.back());
    await page.goto(`${grown.url}/settings`);
    await page.getByRole("link", { name: /^Repetir las preguntas/ }).tap();
    await page.getByRole("button", { name: /^¡Vamos!/ }).tap();
    // no bar to hit by accident
    await expect(page.getByRole("navigation")).toHaveCount(0);
    await page.getByRole("button", { name: "No lo sé" }).tap();
    await back();
    await dialog.getByRole("button", { name: "Seguir aquí" }).tap();
    await expect(page).toHaveURL(/placement/);
    await back();
    await dialog.getByRole("button", { name: "Salir" }).tap();
    await expect(page).toHaveURL(/settings$/);

    const { questions } = await grown.call<Story>("story_get", { id: "eres-tu-hijo" });
    await page.goto(`${grown.url}/stories?id=eres-tu-hijo`);
    await page.getByRole("button", { name: questions[0].options[questions[0].answerIndex].es, exact: true }).tap();
    await page.getByRole("link", { name: "Palabras" }).tap();
    await dialog.getByRole("button", { name: "Salir" }).tap();
    await expect(page).toHaveURL(/words$/);
  });

  test("a new player who has done the quiz isn't sent back to it by Back", async ({ page, fresh }) => {
    await page.goto(`${fresh.url}/stats`);
    await page.getByRole("link", { name: "Inicio" }).tap();
    await page.getByRole("button", { name: /^Empiezo de cero/ }).tap();
    await page.getByRole("button", { name: /^¡Empezamos!/ }).tap();
    await expect(page.getByRole("button", { name: /Sesión rápida/ })).toBeVisible();
    for (let i = 0; i < 3 && !page.url().endsWith("/stats"); i++) {
      await page.evaluate(() => history.back());
      await page.waitForTimeout(300);
      expect(page.url()).not.toContain("/placement");
    }
    await expect(page).toHaveURL(/stats$/);
  });
});

test.describe("when something fails", () => {
  test.use({ ...PHONE, expected: ["una prueba"] });

  test("the error leaves the way on to be pressed", async ({ page, grown }) => {
    const { rounds } = await deal(page, grown, ["choice"]);
    await page.goto(`${grown.url}/play?kind=standard`);
    const robot = player(page, "touch");
    await robot.answer(rounds[0] as never, false);
    await expect(robot.button(/^Seguir/)).toBeVisible();
    await page.evaluate(() => void Promise.reject(new Error("una prueba")));
    await expect(page.getByRole("alert")).toBeVisible();
    await atRest(page);
    await robot.button(/^Seguir/).tap();
    await expect(robot.button(/^Seguir/)).toHaveCount(0);
  });
});

test.describe("on a phone held sideways", () => {
  test.use(SIDEWAYS);

  type Asked = Extract<Round, { type: "choice" | "listen" }>;

  /** Misses each of these in the side screen. */
  async function missAll(page: Page, rounds: Asked[]) {
    for (const round of rounds) {
      const option = (i: number) => page.getByRole("button", { name: round.options[i], exact: true });
      await option((round.answerIndex + 1) % round.options.length).tap();
      const on = page.getByRole("button", { name: /^seguir/ });
      await expect(on).toBeInViewport({ ratio: 1 });
      await expect(option(round.answerIndex)).toBeInViewport({ ratio: 1 });
      await on.tap();
      await expect(on).toHaveCount(0);
    }
  }

  test("after a miss in the side screen the right answer and the way on are in sight", async ({ page, grown }) => {
    const { rounds } = await deal(page, grown, ["choice", "listen"]);
    await page.goto(`${grown.url}/sidecar`);
    await missAll(page, rounds as Asked[]);
  });

  test("they are with a long question and long answers too", async ({ page, grown }) => {
    const rounds = (await deal(page, grown, ["choice", "listen"])).rounds as Asked[];
    for (const round of rounds) {
      if (round.type === "choice") round.prompt = "echar de menos a alguien que se ha ido lejos";
      else round.es = "No me gusta que me digas lo que tengo que hacer.";
      round.options = ["first", "second", "third", "last"].map((n) => `the ${n} of them, which says more than fits on one line`);
    }
    await page.goto(`${grown.url}/sidecar`);
    await missAll(page, rounds);
  });

  test("a story's word stays in sight above its panel", async ({ page, grown }) => {
    await page.goto(`${grown.url}/stories?id=eres-tu-hijo`);
    const word = page.getByRole("button", { name: "trabajo", exact: true }).first();
    await word.tap();
    const panel = page.getByRole("region", { name: "Qué significa" });
    await expect(panel).toBeVisible();
    await expect(async () => {
      const [at, below] = [(await word.boundingBox())!, (await panel.boundingBox())!];
      const bar = (await page.getByRole("link", { name: "← Historias" }).boundingBox())!;
      expect(at.y).toBeGreaterThan(bar.y + bar.height - 1);
      expect(at.y + at.height).toBeLessThan(below.y + 1);
    }).toPass({ timeout: 5000 });
  });
});

test.describe("on a tablet held upright", () => {
  test.use(TABLET);

  test("a word takes the place of the list, and Back brings the list again", async ({ page, grown }) => {
    await page.goto(`${grown.url}/explore`);
    await page.getByRole("searchbox").fill("conocer");
    await page.getByRole("button", { name: /^conocer/ }).first().tap();
    await expect(page.getByRole("heading", { name: "conocer" })).toBeInViewport();
    await expect(page.getByRole("searchbox")).toBeHidden();
    await expect(page.getByRole("button", { name: /Volver/ })).toBeVisible();
    await page.evaluate(() => history.back());
    await expect(page.getByRole("searchbox")).toBeVisible();
    await expect(page).toHaveURL(/explore$/);
  });

  test("beside the nav there is still room for the charts and for a session's progress", async ({ page, grown }) => {
    await page.goto(`${grown.url}/stats`);
    for (const chart of await page.getByRole("main").getByRole("img").all()) expect((await chart.boundingBox())!.width).toBeGreaterThan(280);
    await page.goto(`${grown.url}/play?kind=deep`);
    await expect(page.locator(".round-box")).toBeVisible();
    const dots = await page.getByLabel("Progreso de la sesión").locator("span").evaluateAll((all) => all.map((e) => e.getBoundingClientRect().width));
    expect(dots.length).toBeGreaterThan(20);
    expect(Math.min(...dots)).toBeGreaterThan(2);
    expect(await flaws(page)).toEqual([]);
  });
});
