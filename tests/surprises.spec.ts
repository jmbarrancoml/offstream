import { expect, test, type Page } from "@playwright/test";
import { en } from "@/text/en";
import { asked, asks, ownClipboard } from "./asked";
import { paste } from "./scenes";

// Tests what happens without a click: a full disk, a yt-dlp that breaks, a link from the browser, a file that's missing.

const sintel = "https://www.youtube.com/watch?v=eRsGyueVLvQ";
const card = (page: Page) => page.getByRole("article");
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const nav = (page: Page, screen: keyof typeof en.nav) => page.locator("nav").getByRole("button", { name: en.nav[screen] });

async function open(page: Page, query = "?still") {
  await page.goto(`/${query}`);
  await nav(page, "downloads").waitFor();
}

test("a video that doesn't fit in the disk says so", async ({ page }) => {
  await open(page, "?scene=empty");
  await page.evaluate(() => void (window.pretend.core.space = async () => 2_500_000));
  await paste(page, sintel);
  await expect(card(page).getByRole("alert")).toHaveText(en.draft.noSpace("2.5 MB"));
});

test("Enter before the app knows the video downloads it later", async ({ page }) => {
  await open(page, "?scene=empty&still");
  await page.evaluate(() => {
    const { read } = window.pretend.core;
    window.pretend.core.read = async (...link) => {
      await new Promise((go) => window.addEventListener("click", go, { once: true }));
      return read(...link);
    };
  });
  await paste(page, sintel);
  await expect(card(page)).toContainText(en.draft.reading);
  await page.keyboard.press("Enter");
  await expect(card(page)).toContainText(en.draft.armed);
  expect(await asked(page, "start")).toEqual([]);
  await page.evaluate(() => window.dispatchEvent(new Event("click")));
  await expect(card(page)).toHaveCount(0);
  await expect.poll(async () => (await asked(page, "start")).length).toBe(1);
});

test("Escape leaves a recipe without a name", async ({ page }) => {
  await open(page, "?scene=empty&still");
  await paste(page, sintel);
  const recipe = card(page).getByRole("button", { name: en.recipe.none, exact: true });
  await recipe.click();
  await page.getByRole("menuitem", { name: en.recipe.save }).click();
  const name = page.getByRole("textbox", { name: en.recipe.name });
  await name.fill("For the car");
  await name.press("Escape");
  await expect(name).toHaveCount(0);
  await expect(recipe).toBeVisible();
  expect(await asked(page, "saveSettings")).toEqual([]);
});

test("a video that you have says where it is", async ({ page }) => {
  await open(page);
  await paste(page, sintel);
  await expect(card(page)).toContainText(en.draft.had);
  await asks(page, () => card(page).getByRole("button", { name: en.jobs.show }).click(), ["reveal", "/Users/me/Downloads/Sintel - Open Movie by Blender Foundation.mp4"]);
});

test("the link that you just copied is one press away", async ({ page }) => {
  await ownClipboard(page, sintel);
  await open(page, "?scene=empty");
  const field = page.getByLabel(en.field.label);
  await expect(async () => {
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await expect(field).toHaveAttribute("placeholder", en.field.copied("youtube.com/watch?v=eRsGyueVLvQ"), { timeout: 500 });
  }).toPass();
  await asks(page, () => page.getByRole("button", { name: en.field.useCopied }).click(), ["read", sintel, false]);
  // It doesn't offer the same link twice.
  await page.getByRole("button", { name: en.draft.remove, exact: true }).click();
  await expect(card(page)).toHaveCount(0);
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(field).toHaveAttribute("placeholder", en.field.placeholder);
});

test("a link from the browser and an order from the menu bar arrive", async ({ page }) => {
  await open(page);
  await nav(page, "library").click();
  await asks(page, () => page.evaluate((link) => window.pretend.added.set([link]), sintel), ["read", sintel, false]);
  await expect(card(page)).toHaveCount(1);
  await page.evaluate(() => window.pretend.place.set("settings"));
  await expect(nav(page, "settings")).toHaveAttribute("aria-current", "page");
});

test("many links make one card", async ({ page }) => {
  await open(page, "?scene=empty");
  const text = Array.from({ length: 5 }, (_, i) => `https://vimeo.com/${i}`).join("\n");
  await asks(page, () => paste(page, text), ["readText", text]);
  await expect(card(page)).toHaveCount(1);
  await expect(card(page)).toContainText("5 videos");
});

test("yt-dlp says how it goes, and one press brings it again", async ({ page }) => {
  await open(page);
  await page.evaluate(() => window.pretend.engine.set({ ...window.pretend.engine.get(), state: "installing", progress: 0.4 }));
  const progress = page.locator("nav").getByRole("progressbar");
  await expect(progress).toHaveAttribute("aria-valuenow", "40");
  for (const [kind, action] of [["engine", en.trouble.engine.action], ["offline", en.trouble.offline.action]] as const) {
    await page.evaluate((kind) => window.pretend.engine.set({ ...window.pretend.engine.get(), state: "failed", trouble: { kind, detail: "it broke" } }), kind);
    await expect(page.locator("nav")).toContainText(en.trouble[kind].title);
    const { length } = await asked(page, "updateEngine");
    await press(page, action);
    // The error goes away, and the app called the core once.
    await expect(page.locator("nav").getByRole("alert")).toHaveCount(0);
    expect(await asked(page, "updateEngine")).toHaveLength(length + 1);
  }
});

test("one that will try again counts the seconds, and you can go first", async ({ page }) => {
  await page.clock.install();
  await open(page);
  await page.evaluate(() => window.pretend.jobs.set(window.pretend.jobs.get().map((job) => (job.id === "c" ? { ...job, retryAt: Date.now() / 1000 + 45 } : job))));
  const failed = page.getByRole("region", { name: en.jobs.failed, exact: true });
  await expect(failed).toContainText(en.jobs.retryIn("45 s"));
  await page.clock.runFor(5000);
  await expect(failed).toContainText(en.jobs.retryIn("40 s"));
  await asks(page, () => failed.getByRole("button", { name: en.jobs.retry, exact: true }).click(), ["retry", "c"]);
});

test("what can't be done says why, and stays until you close it", async ({ page }) => {
  await page.clock.install();
  await open(page);
  const message = page.getByRole("region", { name: en.parts.messages }).getByRole("alert");
  for (const [reason, title, text] of [
    [{ kind: "folder", detail: "The disk isn't there" }, en.trouble.folder.title, "The disk isn't there"],
    ["No such file", en.trouble.unknown.title, "No such file"],
  ] as const) {
    await page.evaluate((reason) => {
      window.pretend.core.pauseAll = () => Promise.reject(reason);
    }, reason);
    await press(page, en.jobs.pauseAll);
    await expect(message).toContainText(title);
    await expect(message).toContainText(text);
    await page.clock.runFor(60_000);
    await expect(message).toBeVisible();
    await message.getByRole("button", { name: en.player.close }).click();
    await page.clock.runFor(1000);
    await expect(message).toHaveCount(0);
  }
});

test("a message waits while you point at it", async ({ page }) => {
  await page.clock.install();
  await open(page);
  await nav(page, "library").click();
  await press(page, en.library.more);
  await page.locator("[popover]:popover-open").getByRole("menuitem", { name: en.library.bring }).click();
  const message = page.getByRole("region", { name: en.parts.messages }).getByRole("status");
  await message.hover();
  await page.clock.runFor(60_000);
  await expect(message).toBeVisible();
  // The time also stops when you reach its button with the keyboard.
  await message.getByRole("button", { name: en.player.close }).focus();
  await page.mouse.move(0, 0);
  await message.getByRole("button", { name: en.player.close }).blur();
  await message.getByRole("button", { name: en.player.close }).focus();
  await page.clock.runFor(60_000);
  await expect(message).toBeVisible();
  await message.getByRole("button", { name: en.player.close }).blur();
  await page.clock.runFor(10_000);
  await expect(message).toHaveCount(0);
});

test("a channel that is gone can be looked at again", async ({ page }) => {
  await open(page);
  await page.evaluate(() => window.pretend.follows.set(window.pretend.follows.get().map((one) => (one.id === "closed" ? { ...one, trouble: { kind: "offline", detail: "" } } : one))));
  await nav(page, "following").click();
  const channel = page.getByRole("main").getByRole("listitem").filter({ hasText: "Peach" });
  await expect(channel).toContainText(en.trouble.offline.title);
  await asks(page, () => channel.getByRole("button", { name: en.trouble.offline.action }).click(), ["checkFollows", "closed"]);
  await expect(channel.getByRole("alert")).toHaveCount(0);
});

test("a file that the window can't play opens in another program", async ({ page }) => {
  await open(page);
  await page.evaluate(() => void (window.pretend.core.play = async () => "/nothing.mp4"));
  await nav(page, "library").click();
  await page.getByRole("button", { name: en.player.play("Caminandes theme") }).click();
  const player = page.getByRole("dialog");
  await expect(player).toContainText(en.player.cant);
  await asks(page, () => player.getByText(en.player.outside).last().click(), ["open", "/Users/me/Downloads/Caminandes theme.mp4"]);
});

test("a cover that is gone leaves a drawing in its place", async ({ page }) => {
  await page.route("**/*.jpg", (route) => route.abort());
  await open(page);
  await expect(page.getByRole("main").getByRole("listitem").first()).toBeVisible();
  await expect(page.getByRole("main").locator("img")).toHaveCount(0);
});

test("a port that another program uses says so", async ({ page }) => {
  await open(page);
  await page.evaluate(() => void (window.pretend.core.remoteAddress = () => Promise.reject("busy")));
  await nav(page, "settings").click();
  const row = page.locator(`[data-setting="${en.settings.remote}"]`);
  await row.getByRole("switch").first().click();
  await expect(row).toContainText(en.settings.remoteBusy);
});
