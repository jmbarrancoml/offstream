import AxeBuilder from "@axe-core/playwright";
import { expect, test, type Page } from "@playwright/test";
import { en } from "@/text/en";
import { es } from "@/text/es";
import { misplaced } from "./misplaced";
import { scenes } from "./scenes";

// Checks each screen in three ways: its accessibility with axe, that nothing is cut or on top of something else, and that
// it looks the same as its saved picture. If you change the design on purpose, save the new pictures with `pnpm pictures`.

const texts = { en, es };
const sizes = { wide: { width: 1180, height: 800 }, narrow: { width: 720, height: 640 }, phone: { width: 390, height: 780 } };

type Look = { language?: keyof typeof texts; size?: keyof typeof sizes; theme?: "light" | "dark" };

/** Opens a scene with a fixed date, the same downloads and no animations. Returns the errors that the page logs. */
async function open(page: Page, name: string, { language = "en", size = "wide", theme = "light" }: Look = {}) {
  const wrong: string[] = [];
  page.on("console", (message) => message.type() === "error" && wrong.push(message.text()));
  page.on("pageerror", (error) => wrong.push(error.message));
  await page.clock.setFixedTime(new Date("2026-12-25T12:00:00+01:00"));
  await page.emulateMedia({ colorScheme: theme, reducedMotion: "reduce" });
  await page.setViewportSize(sizes[size]);
  const { empty, go } = scenes[name];
  await page.goto(`/?still&language=${language}${empty ? "&scene=empty" : ""}${size === "phone" ? "&phone" : ""}`);
  await page.locator(`html[lang=${language}] nav`).waitFor();
  await go(page, texts[language]);
  await page.mouse.move(0, 0);
  // Waits until the images load and the animations end.
  await page.evaluate(async () => {
    await Promise.all([...document.images].map((image) => image.decode().catch(() => {})));
    await Promise.all(document.getAnimations().filter((one) => one.effect?.getComputedTiming().endTime !== Infinity && one.playState === "running").map((one) => one.finished.catch(() => {})));
  });
  return wrong;
}

test.use({ timezoneId: "Europe/Madrid" });

for (const name of Object.keys(scenes)) {
  for (const theme of ["light", "dark"] as const)
    test(`${name} works without seeing it, in ${theme}`, async ({ page, browserName }) => {
      test.skip(browserName !== "chromium", "the answer is the same in both");
      expect(await open(page, name, { theme }), "errors of the page").toEqual([]);
      const { violations } = await new AxeBuilder({ page }).analyze();
      expect(violations.map(({ id, help, nodes }) => ({ id, help, where: nodes.map(({ target }) => target.join(" ")).slice(0, 4) }))).toEqual([]);
    });

  for (const language of ["en", "es"] as const)
    for (const size of ["wide", "narrow", "phone"] as const)
      test(`${name} fits, ${size} in ${language}`, async ({ page }) => {
        expect(await open(page, name, { language, size }), "errors of the page").toEqual([]);
        // Tall enough to show everything without scrolling.
        await page.setViewportSize({ ...sizes[size], height: 4000 });
        expect(await page.evaluate(misplaced)).toEqual({ outside: [], cut: [], over: [], loose: [], squeezed: [] });
      });

  for (const look of [{ theme: "light" }, { theme: "dark" }, { size: "phone" }] satisfies Look[]) {
    const kind = "size" in look ? look.size : look.theme;
    test(`${name} looks the same, ${kind}`, async ({ page, browserName }) => {
      test.skip(browserName !== "webkit", "the window of the app is WebKit");
      await open(page, name, look);
      // It hides the video, because the system's controls appear and disappear.
      await expect(page).toHaveScreenshot(`${name}-${kind}.png`, { mask: [page.locator("video")] });
    });
  }
}
