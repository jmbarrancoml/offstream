import { expect, test, type Locator, type Page } from "@playwright/test";
import type { Follow } from "@/core/types";
import { en } from "@/text/en";
import { bunny, settings, usual } from "../dev/fixture";
import { asked, asks, copied, ownClipboard, walk, type Step } from "./asked";
import { paste } from "./scenes";

// Tests the buttons of the queue, the library and the followed channels, and the call that each one makes to the core.

const sintel = "https://www.youtube.com/watch?v=eRsGyueVLvQ";
const mod = "ControlOrMeta";

async function open(page: Page, screen: keyof typeof en.nav = "downloads", query = "?still") {
  await page.goto(`/${query}`);
  await page.locator("nav").getByRole("button", { name: en.nav[screen] }).click();
}

const group = (page: Page, name: string) => page.getByRole("region", { name, exact: true });
const row = (page: Page, text: string) => page.getByRole("main").getByRole("listitem").filter({ hasText: text });
const button = (where: Locator, name: string) => where.getByRole("button", { name, exact: true });
/** Opens a menu and clicks one of its items. */
async function choose(page: Page, menu: Locator, name: string) {
  await menu.click();
  await page.locator("[popover]:popover-open").locator("[role^=menuitem]").filter({ hasText: name }).first().click();
}
const more = (page: Page, name: string) => page.getByRole("button", { name: `${en.library.more}, ${name}` });
const said = (page: Page, text: string) => expect(page.getByRole("status").filter({ hasText: text })).toBeVisible();

test("the buttons of a download", async ({ page }) => {
  await open(page);
  const { jobs } = en;
  const active = group(page, jobs.active);
  await asks(page, () => button(active, jobs.pause).first().click(), ["pause", "a"]);
  await asks(page, () => button(active, jobs.resume).click(), ["resume", "a"]);
  await asks(page, () => button(row(page, "Caminandes theme"), jobs.stop).click(), ["remove", "b"]);
  // The next download starts in its place. Until it does, the rows can still move.
  await expect(group(page, jobs.waiting).getByRole("listitem")).toHaveCount(1);
  await asks(page, () => button(group(page, jobs.waiting), jobs.startNow).click(), ["resume", "e"]);
  await asks(page, () => button(group(page, jobs.done), jobs.show).click(), ["reveal", "/Users/me/Downloads/trailer.mp4"]);
  await asks(page, () => button(group(page, jobs.done), jobs.hide).click(), ["remove", "f"]);
});

test("the button of each group", async ({ page }) => {
  await open(page);
  const { jobs } = en;
  await asks(page, () => button(page.getByRole("main"), jobs.pauseAll).click(), ["pauseAll"]);
  await asks(page, () => button(page.getByRole("main"), jobs.resumeAll).click(), ["resumeAll"]);
  await asks(page, () => button(page.getByRole("main"), jobs.retryFailed).click(), ["retryFailed"]);
  await asks(page, () => button(page.getByRole("main"), jobs.clearDone).click(), ["clearDone"]);
  await expect(group(page, jobs.done)).toHaveCount(0);
});

/** Leaves four downloads waiting: two that were there and two new ones. */
async function queue(page: Page) {
  await open(page);
  for (const link of ["https://vimeo.com/1", "https://vimeo.com/2"]) {
    await paste(page, link);
    await button(page.getByRole("article"), en.draft.download).click();
    await expect(page.getByRole("article")).toHaveCount(0);
  }
  const waiting = group(page, en.jobs.waiting).getByRole("listitem");
  await expect(waiting).toHaveCount(4);
  return waiting;
}

test("one button downloads all the links", async ({ page }) => {
  await open(page, "downloads", "?scene=empty&still");
  for (const link of ["https://vimeo.com/1", "https://vimeo.com/2"]) await paste(page, link);
  await button(page.getByRole("main"), en.draft.downloadAll(2)).click();
  await expect(page.getByRole("article")).toHaveCount(0);
  expect((await asked(page, "start")).map(([, probe]) => (probe as { url: string }).url).sort()).toEqual(["https://vimeo.com/1", "https://vimeo.com/2"]);
});

test("the picture of a link shows the moment under the pointer", async ({ page }) => {
  await open(page, "downloads", "?scene=empty&still");
  await paste(page, sintel);
  const picture = page.getByRole("article").locator(".aspect-video").first();
  await expect(picture).toHaveText("14:48");
  await picture.hover();
  await expect(picture).toHaveText("7:24");
  await expect(picture.locator("i")).toHaveCSS("background-image", /sintel-3/);
  await page.mouse.move(0, 0);
  await expect(picture).toHaveText("14:48");
});

test("the name of a button stays while you point at it", async ({ page }) => {
  await open(page);
  const pause = button(group(page, en.jobs.active), en.jobs.pause).first();
  const tip = page.locator("[role=tooltip]:popover-open");
  await pause.hover();
  await expect(tip).toHaveText(en.jobs.pause);
  await tip.hover();
  // Longer than the tooltip takes to close.
  await page.waitForTimeout(400);
  await expect(tip).toBeVisible();
  await page.mouse.move(0, 0);
  await expect(tip).toHaveCount(0);
});

test("the order of the queue", async ({ page }) => {
  const waiting = await queue(page);
  const moves = () => asked(page, "move");
  const handle = (at: number) => waiting.nth(at).getByRole("button", { name: /^Move / });

  await handle(0).press("ArrowDown");
  await expect.poll(moves).toHaveLength(1);
  // The first goes before the third.
  expect((await moves())[0].slice(0, 2)).toEqual(["move", "d"]);
  await expect(waiting.first()).toContainText("the making of");
  await handle(1).press("ArrowUp");
  await expect.poll(moves).toHaveLength(2);
  expect((await moves())[1]).toEqual(["move", "d", "e"]);
  // The first one can't go up, and the last one can't go down.
  await handle(0).press("ArrowUp");
  await handle(3).press("ArrowDown");
  expect(await moves()).toHaveLength(2);
  await handle(2).press("ArrowDown");
  await expect.poll(moves).toHaveLength(3);
  expect((await moves())[2][2]).toBe("last");

  await button(waiting.last(), en.jobs.first).click();
  await expect.poll(moves).toHaveLength(4);
  expect((await moves())[3][2]).toBe("first");
  await expect(waiting.nth(1)).toContainText("Open movies");
  await waiting.nth(2).dragTo(waiting.nth(1));
  await expect.poll(moves).toHaveLength(5);
  expect((await moves())[4]).toEqual(["move", "e", "d"]);
  // The dragged row is pale until you drop it.
  for (const at of [0, 1, 2, 3]) await expect(waiting.nth(at)).toHaveCSS("opacity", "1");
});

test("the ones that wait say how long everything takes", async ({ page }) => {
  await open(page);
  await expect(group(page, en.jobs.waiting)).toContainText(/\d+ (s|min|h)\b.* left/);
  await button(page.getByRole("main"), en.jobs.pauseAll).click();
  await expect(page.getByRole("main")).not.toContainText(/ left/);
});

test("several downloads at once", async ({ page }) => {
  const waiting = await queue(page);
  const { jobs } = en;
  const title = (at: number) => waiting.nth(at).locator("p").first();
  await title(0).click({ modifiers: [mod] });
  await title(2).click({ modifiers: ["Shift"] });
  await expect(page.getByText(jobs.selected(3))).toBeVisible();
  await title(1).click({ modifiers: [mod] });
  await expect(page.getByText(jobs.selected(2))).toBeVisible();
  await button(page.getByRole("main"), jobs.unselect).click();
  await expect(page.getByText(jobs.selected(2))).toHaveCount(0);

  await title(0).click({ modifiers: [mod] });
  await title(1).click({ modifiers: [mod] });
  await asks(page, () => button(group(page, jobs.waiting), jobs.removeSelected).click(), ["remove", "d"], ["remove", "e"]);
  await expect(waiting).toHaveCount(2);
  await title(0).click({ modifiers: [mod] });
  await title(1).click();
  await expect(page.getByText(jobs.selected(1))).toHaveCount(0);
});

test("a failure in the queue updates yt-dlp and tries again", async ({ page }) => {
  await open(page);
  const failed = group(page, en.jobs.failed);
  await expect(failed).toContainText(en.trouble.blocked.title);
  await failed.getByText(en.troubleDetail).click();
  await expect(failed).toContainText("HTTP Error 403");
  await asks(page, () => button(failed, en.trouble.blocked.action).click(), ["updateEngine"], ["retry", "c", undefined]);
  await expect(failed).toHaveCount(0);
});

test("the session of a browser opens a private video", async ({ page }) => {
  await open(page, "downloads", "?scene=empty");
  await paste(page, "https://example.com/private");
  const card = page.getByRole("article");
  await asks(page, () => choose(page, button(card, en.trouble.login.action), "Firefox"), ["save", { ...settings, browser: "firefox" }], ["read", "https://example.com/private", false]);
});

test("the password of a video", async ({ page }) => {
  await open(page, "downloads", "?scene=empty");
  await paste(page, "https://vimeo.com/password");
  const card = page.getByRole("article");
  await card.getByLabel(en.draft.password).fill("a test");
  await asks(page, () => button(card, en.draft.unlock).click(), ["unlock", "https://vimeo.com/password", "a test"], ["read", "https://vimeo.com/password", false]);
});

test("the menu of the downloads", async ({ page }) => {
  await open(page, "downloads", "?scene=empty&still");
  const menu = page.getByRole("button", { name: en.field.more, exact: true });
  await asks(page, () => choose(page, menu, en.field.private), ["goPrivate", true]);
  await page.keyboard.press("Escape");
  await asks(page, () => page.getByRole("button", { name: en.field.privateOff }).click(), ["goPrivate", false]);
  await asks(page, () => choose(page, menu, en.jobs.sleep), ["sleepAtTheEnd", true]);
  await page.keyboard.press("Escape");
  await asks(page, () => choose(page, menu, en.field.file), ["readFile"]);
  await expect(page.getByRole("article")).toContainText("5 videos");
});

test("the button of the empty screen pastes", async ({ page }) => {
  await ownClipboard(page, sintel);
  await open(page, "downloads", "?scene=empty");
  await asks(page, () => page.getByRole("button", { name: en.empty.paste, exact: true }).click(), ["read", sintel, false]);
});

test("a link can be dropped on any screen", async ({ page }) => {
  await open(page, "library");
  const drop = (kind: string, text: string) =>
    page.evaluate(
      ([kind, text]) => {
        const data = new DataTransfer();
        data.setData(kind, text);
        const over = new DragEvent("dragover", { dataTransfer: data, bubbles: true, cancelable: true });
        document.body.dispatchEvent(over);
        document.body.dispatchEvent(new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true }));
        return over.defaultPrevented;
      },
      [kind, text],
    );
  await asks(page, async () => expect(await drop("text/uri-list", sintel)).toBe(true), ["read", sintel, false]);
  await asks(page, async () => expect(await drop("text/plain", "look at youtu.be/abc, it is good")).toBe(true), ["read", "https://youtu.be/abc", false]);
  await expect(page.getByRole("article")).toHaveCount(2);
});

test("the search with ⌘K does what it says", async ({ page }) => {
  await ownClipboard(page, sintel);
  await open(page);
  const run = async (name: string) => {
    await page.keyboard.press(`${mod}+k`);
    await page.keyboard.type(name);
    await page.getByRole("option", { name }).first().click();
    await expect(page.getByRole("dialog")).toBeHidden();
  };
  await asks(page, () => run(en.commands.paste), ["read", sintel, false]);
  for (const [name, call] of [
    [en.jobs.pauseAll, ["pauseAll"]],
    [en.jobs.resumeAll, ["resumeAll"]],
    [en.jobs.retryFailed, ["retryFailed"]],
    [en.field.private, ["goPrivate", true]],
    [en.jobs.sleep, ["sleepAtTheEnd", true]],
    [en.following.checkOne, ["checkFollows"]],
    [en.following.file, ["followFile"]],
    [en.field.file, ["readFile"]],
  ] as [string, [string, ...unknown[]]][])
    await asks(page, () => run(name), call);

  await run(en.details.tempo);
  const options = page.getByRole("complementary", { name: en.details.title });
  await expect(options.getByRole("radio", { name: en.details.tabs.sound })).toBeChecked();
  await run(en.settings.limit);
  await expect(page.locator(`[data-setting="${en.settings.limit}"]`).getByRole("combobox")).toBeFocused();
  await run(en.nav.library);
  await expect(page.getByRole("searchbox", { name: en.library.search })).toBeVisible();
});

test("the search with ⌘K works with the keyboard alone, and with the mouse", async ({ page }) => {
  await open(page);
  const search = page.getByRole("dialog", { name: en.commands.placeholder });
  const field = search.getByRole("combobox");
  const lines = search.getByRole("option");
  /** The selected command. The field also points to it, for screen readers. */
  const on = async (at: number) => {
    await expect(lines.nth(at)).toHaveAttribute("aria-selected", "true");
    await expect(search.locator("[aria-selected=true]")).toHaveCount(1);
    await expect(field).toHaveAttribute("aria-activedescendant", (await lines.nth(at).getAttribute("id"))!);
  };
  await page.keyboard.press(`${mod}+k`);
  await expect(search.getByRole("group", { name: en.commands.groups.now })).toBeVisible();
  await on(0);
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await on(2);
  await page.keyboard.press("ArrowUp");
  await on(1);
  // Going up from the first one selects the last.
  await page.keyboard.press("ArrowUp");
  await page.keyboard.press("ArrowUp");
  await on((await lines.count()) - 1);
  await page.keyboard.press("ArrowDown");
  await lines.nth(3).hover();
  await on(3);

  await page.keyboard.type(en.jobs.pauseAll);
  await on(0);
  await expect(search).not.toContainText(en.parts.none(en.jobs.pauseAll));
  await asks(page, () => page.keyboard.press("Enter"), ["pauseAll"]);
  await expect(search).toBeHidden();

  await page.keyboard.press(`${mod}+k`);
  await page.keyboard.type("nothing like this");
  await expect(search).toContainText(en.parts.none("nothing like this"));
  await expect(field).not.toHaveAttribute("aria-activedescendant");
  await page.keyboard.press("Enter");
  await expect(search).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(search).toBeHidden();
});

test("the small things of the menus, the fields and the buttons", async ({ page }) => {
  await open(page, "library");
  // A click on the search icon focuses the field.
  const field = page.getByRole("searchbox", { name: en.library.search });
  await field.blur();
  await field.locator("xpath=..").locator("svg").click();
  await expect(field).toBeFocused();

  await page.getByRole("button", { name: en.library.more, exact: true }).click();
  const line = page.locator("[popover]:popover-open").getByRole("menuitem", { name: en.library.check });
  await line.hover();
  await expect(line).toBeFocused();
  await page.keyboard.press("Escape");

  // The tooltip of the close button also shows the Escape key.
  await page.getByRole("button", { name: en.player.play("Sintel - Open Movie by Blender Foundation") }).click();
  await button(page.getByRole("dialog"), en.player.close).hover();
  await expect(page.locator("[role=tooltip]:popover-open")).toHaveText(`${en.player.close}Esc`);
  await page.keyboard.press("Escape");

  await page.locator("nav").getByRole("button", { name: en.nav.settings }).click();
  const update = button(page.getByRole("main"), en.settings.update);
  await expect(update.locator("svg")).toHaveCount(0);
  await page.evaluate(() => window.pretend.engine.set({ ...window.pretend.engine.get(), state: "checking" }));
  await expect(update).toHaveAttribute("aria-busy", "true");
  await expect(update.locator("svg")).toBeVisible();
  const { length } = await asked(page, "updateEngine");
  await update.click({ force: true });
  expect(await asked(page, "updateEngine")).toHaveLength(length);
});

test("the time to undo stops while you are on the row", async ({ page }) => {
  await open(page, "library");
  const theme = row(page, "Caminandes theme");
  const undo = button(theme, en.parts.undoOf("Caminandes theme"));
  const clock = () => theme.evaluate((row) => row.getAnimations({ subtree: true }).find((one) => Number(one.effect?.getTiming().duration) > 1000)?.playState);
  await button(theme, en.parts.remove("Caminandes theme")).click();
  await expect(undo).toHaveText(en.parts.undo);
  await expect(theme.getByRole("status")).toHaveText(en.parts.removed("Caminandes theme"));
  await expect.poll(clock).toBe("paused");
  await page.mouse.move(0, 0);
  await expect.poll(clock).toBe("running");
  await theme.hover();
  await expect.poll(clock).toBe("paused");
  await page.mouse.move(0, 0);
  // It also stops with the keyboard. The browser needs a key press first, to know that you're using it.
  await undo.blur();
  await page.keyboard.press("Tab");
  await undo.focus();
  await expect.poll(clock).toBe("paused");
  await undo.blur();
  await expect.poll(clock).toBe("running");
  await undo.click();
  await expect(button(theme, en.parts.remove("Caminandes theme"))).toBeVisible();
  await expect(theme.getByRole("status")).toBeEmpty();
  expect(await asked(page, "trash")).toEqual([]);
});

test("the menu of a file of the library", async ({ page }) => {
  await ownClipboard(page);
  await open(page, "library");
  const film = "Sintel - Open Movie by Blender Foundation";
  const path = `/Users/me/Downloads/${film}.mp4`;
  const { library } = en;
  await asks(page, () => choose(page, more(page, film), en.player.outside), ["open", path]);
  await asks(page, () => choose(page, more(page, film), library.source), ["openLink", sintel]);
  await choose(page, more(page, film), library.copyLink);
  expect(await copied(page)).toBe(sintel);
  await asks(page, () => choose(page, more(page, film), library.protect), ["protect", "2", false]);
  await page.keyboard.press("Escape");
  await asks(page, () => button(row(page, film), en.jobs.show).click(), ["reveal", path]);
  await asks(page, () => button(row(page, "Cosmos Laundromat"), library.again).click(), ["read", bunny.url, false]);
  await expect(page.getByRole("article")).toBeVisible();
});

test("a file goes to the Trash when nobody undoes it", async ({ page }) => {
  await open(page, "library");
  const theme = row(page, "Caminandes theme");
  await button(theme, en.parts.remove("Caminandes theme")).click();
  await page.mouse.move(0, 0);
  expect(await asked(page, "trash")).toEqual([]);
  await expect.poll(() => asked(page, "trash"), { timeout: 15_000 }).toEqual([["trash", "3"]]);
  await expect(theme).toHaveCount(0);
  // You can download a file again from its menu, even if you still have it.
  await asks(page, () => choose(page, more(page, "Big Buck Bunny, trailer"), en.library.again), ["read", bunny.url, false]);
});

test("a new name in the library", async ({ page }) => {
  await open(page, "library");
  const field = page.getByRole("textbox", { name: en.library.rename });
  await button(page.getByRole("main"), "Caminandes theme").click();
  await field.fill("something else");
  await field.press("Escape");
  await button(page.getByRole("main"), "Caminandes theme").click();
  await expect(field).toBeFocused();
  // The whole name is selected, so what you type replaces it.
  await page.keyboard.type("  Llamas ");
  await asks(page, () => field.press("Enter"), ["rename", "3", "Llamas"]);
  await expect(button(page.getByRole("main"), "Llamas")).toBeVisible();
  // An empty name or the same name doesn't change anything.
  for (const name of ["", "Llamas"]) {
    await button(page.getByRole("main"), "Llamas").click();
    await field.fill(name);
    await field.press("Enter");
  }
  expect(await asked(page, "rename")).toHaveLength(1);
});

test("the library in each order, and its parts", async ({ page }) => {
  await open(page, "library");
  const { library } = en;
  const main = page.getByRole("main");
  const names = () => main.getByRole("listitem").locator("button[title]").allInnerTexts();
  const [trailer, film, theme, cosmos, music] = ["Big Buck Bunny, trailer", "Sintel - Open Movie by Blender Foundation", "Caminandes theme", "Cosmos Laundromat", "Sintel, the soundtrack"];
  await expect.poll(names).toEqual([trailer, film, theme, cosmos, music]);
  let now = library.sortItem.recent;
  for (const [order, expected] of [
    [library.sortItem.name, [trailer, theme, cosmos, film, music]],
    [library.sortItem.size, [film, cosmos, trailer, music, theme]],
    [library.sortItem.author, [trailer, film, theme, cosmos, music]],
    [library.sortItem.published, [trailer, theme, cosmos, film, music]],
    [library.sortItem.recent, [trailer, film, theme, cosmos, music]],
  ] as const) {
    await choose(page, button(main, now), order);
    await expect.poll(names, order).toEqual(expected);
    now = order;
  }
  await main.getByText(library.sound, { exact: true }).click();
  await expect.poll(names).toEqual([theme, music]);
  await main.getByText(library.video, { exact: true }).click();
  await expect.poll(names).toEqual([trailer, film, cosmos]);
  await main.getByText(library.all, { exact: true }).click();
  await page.getByRole("searchbox").fill("morgenstern");
  await expect.poll(names).toEqual([music]);
  await page.getByRole("searchbox").fill("nothing like this");
  await expect(page.getByText(en.parts.none("nothing like this"))).toBeVisible();
  // The library has files, so it doesn't show the text for an empty one.
  await expect(page.getByText(library.emptyText)).toHaveCount(0);
});

test("the menu of the library", async ({ page }) => {
  await open(page, "library");
  const { library } = en;
  const menu = page.getByRole("button", { name: library.more, exact: true });
  await asks(page, () => choose(page, menu, library.bring), ["pickFolder"], ["bring", "/Users/me/Movies"]);
  await said(page, library.brought(12));
  await asks(page, () => choose(page, menu, library.check), ["checkOriginals"]);
  await choose(page, menu, library.space);
  await page.keyboard.press("Escape");
  const space = page.getByRole("list", { name: library.space });
  await space.getByRole("button", { name: "Jan Morgenstern" }).click();
  await expect(page.getByRole("searchbox")).toHaveValue("Jan Morgenstern");
  await expect(space).toHaveCount(0);
});

test("the player opens and closes", async ({ page }) => {
  await open(page, "library");
  const player = page.getByRole("dialog");
  const start = page.getByRole("button", { name: en.player.play("Sintel - Open Movie by Blender Foundation") });
  await asks(page, () => start.click(), ["play", "/Users/me/Downloads/Sintel - Open Movie by Blender Foundation.mp4"], ["transcript", "2"]);
  await button(player, en.player.close).click();
  await expect(player).toBeHidden();
  // The space bar opens and closes it, like in Finder. A click outside also closes it.
  await start.focus();
  await page.keyboard.press("Space");
  await expect(player).toBeVisible();
  await player.evaluate((dialog: HTMLElement) => dialog.focus());
  await page.keyboard.press("Space");
  await expect(player).toBeHidden();
  await start.click();
  await player.getByRole("heading").click();
  await expect(player).toBeVisible();
  await page.mouse.click(4, 4);
  await expect(player).toBeHidden();
  await start.click();
  // The browser sends the close event late. If you open the player again before it arrives, it has to stay open.
  await button(player, en.player.close).evaluate(async (close: HTMLElement, play) => {
    close.click();
    await new Promise<void>(queueMicrotask);
    (play as HTMLElement).click();
    await new Promise((shown) => setTimeout(shown, 100));
  }, await start.elementHandle());
  await expect(player).toBeVisible();
  await player.getByRole("searchbox").fill("nothing like this");
  await expect(player).toContainText(en.player.none);
  await asks(page, () => button(player, en.player.outside).click(), ["open", "/Users/me/Downloads/Sintel - Open Movie by Blender Foundation.mp4"]);
  await expect(player).toBeHidden();
});

const following = en.following;
const channel = (page: Page) => row(page, "Blender Studio");
const year = new Date().getFullYear();

/** The first channel of the fake core, as it starts. */
const first = {
  rules: { noShorts: true, noLives: false, noMembers: true, with: "", without: "", from: "2026-01-01", shortest: null, longest: null, perDay: 3 },
  keep: { count: 20, days: null },
  quiet: false,
};
type Rules = Follow["rules"];

test("the rules of a channel change only what they say", async ({ page }) => {
  test.slow();
  await open(page, "following");
  let rules: Rules = first.rules;
  const rule = (does: string, act: Step<Follow>["act"], patch: Partial<Rules>): Step<Follow> => ({ does, act, gives: { rules: (rules = { ...rules, ...patch }) } });
  const keep = (answer: string, value: Follow["keep"]): Step<Follow> => ({ does: answer, act: (one) => word(one, 3, answer), gives: { keep: value } });
  /** The four words of the sentence, in their order. */
  async function word(one: Page, at: number, answer: string) {
    await choose(one, channel(one).locator("button.word").nth(at), answer);
    // The menu with the kinds of video stays open, so you can choose several.
    await one.keyboard.press("Escape");
  }
  const write = (name: string, text: string) => async (one: Page) => {
    const field = channel(one).getByRole("textbox", { name });
    await field.fill(text);
    await field.press("Enter");
  };

  await button(channel(page), following.rules).click();
  await walk<Follow>(page, "saveFollow", 1, { ...first, paused: false } as Follow, [
    // The first call has all the fields of the channel, so the comparison starts from it.
    { does: "the first change", act: (one) => word(one, 0, following.skip.livesItem), gives: expect.objectContaining({ rules: (rules = { ...rules, noLives: true }) }) },
    rule("Shorts", (one) => word(one, 0, following.skip.shortsItem), { noShorts: false }),
    rule("members", (one) => word(one, 0, following.skip.membersItem), { noMembers: false }),
    rule("any date", (one) => word(one, 1, following.from.anyItem), { from: null }),
    rule("last year", (one) => word(one, 1, following.from.yearItem(year - 1)), { from: `${year - 1}-01-01` }),
    ...[1, 5, 10].map((n) => rule(`${n} a day`, (one) => word(one, 2, following.most.perDayItem(n)), { perDay: n })),
    rule("no daily limit", (one) => word(one, 2, following.most.anyItem), { perDay: null }),
    keep(following.keep.allItem, { count: null, days: null }),
    keep(following.keep.lastItem(50), { count: 50, days: null }),
    keep(following.keep.daysItem(7), { count: null, days: 7 }),
    rule("with words", write(following.with, "open, film"), { with: "open, film" }),
    rule("without words", write(following.without, "trailer"), { without: "trailer" }),
    rule("at least", write(following.shortest, "1,5"), { shortest: 90 }),
    rule("at most", write(following.longest, "60"), { longest: 3600 }),
    rule("no limit", write(following.longest, "0"), { longest: null }),
    { does: "quiet", act: (one) => channel(one).getByRole("switch", { name: following.quiet }).click(), gives: { quiet: true } },
  ]);
});

test("the menu of the cleaning marks only the answer that is on", async ({ page }) => {
  await open(page, "following");
  const { keep } = following;
  const menu = channel(page).locator("button.word").nth(3);
  let now = keep.lastItem(20);
  for (const next of [keep.daysItem(30), keep.allItem, keep.lastItem(5), null]) {
    await menu.click();
    const answers = page.locator("[popover]:popover-open").getByRole("menuitemradio");
    await expect(answers.and(page.locator("[aria-checked=true]"))).toHaveText([now]);
    if (next) await page.getByRole("menuitemradio", { name: next, exact: true }).click();
    now = next ?? now;
  }
});

test("“this week” starts on Monday", async ({ page }) => {
  await page.clock.setFixedTime(new Date("2026-12-27T12:00:00"));
  await open(page, "following");
  await choose(page, channel(page).locator("button.word").nth(1), following.from.weekItem);
  await expect.poll(async () => ((await asked(page, "saveFollow")).at(-1)?.[1] as Follow | undefined)?.rules.from).toBe("2026-12-21");
});

test("the menu of a channel", async ({ page }) => {
  await ownClipboard(page);
  await open(page, "following");
  const menu = more(page, "Blender Studio");
  await asks(page, () => choose(page, menu, following.checkOne), ["checkFollows", "blender"]);
  await asks(page, () => choose(page, menu, following.pause), ["saveFollow", expect.objectContaining({ id: "blender", paused: true })]);
  await expect(channel(page)).toContainText(following.paused);
  await asks(page, () => choose(page, menu, following.resume), ["saveFollow", expect.objectContaining({ id: "blender", paused: false })]);
  await asks(page, () => choose(page, menu, en.library.source), ["openLink", "https://www.youtube.com/@blender"]);
  await asks(page, () => page.getByRole("button", { name: following.check }).click(), ["checkFollows"]);
  await asks(page, () => choose(page, page.getByRole("button", { name: en.library.more, exact: true }), following.file), ["followFile"]);
  await said(page, following.added(1));
  await asks(page, () => choose(page, menu, following.stop), ["unfollow", "blender"]);
  await expect(channel(page)).toHaveCount(0);
});

test("the podcast of a channel", async ({ page }) => {
  await ownClipboard(page);
  await open(page, "following");
  // It needs the page for the phone. If that's off, the app opens its setting.
  await choose(page, more(page, "Blender Studio"), following.podcast);
  await page.locator(`[data-setting="${en.settings.remote}"]`).getByRole("switch").first().click();
  await page.locator("nav").getByRole("button", { name: en.nav.following }).click();
  await choose(page, more(page, "Blender Studio"), following.podcast);
  await said(page, following.podcastCopied);
  expect(await copied(page)).toBe("http://127.0.0.1:8765/feed/blender.xml?key=a1b2c3");
});

test("the first channel can come from a file", async ({ page }) => {
  await open(page, "following", "?scene=empty");
  await asks(page, () => button(page.getByRole("main"), following.file).click(), ["followFile"]);
  await expect(row(page, "Ton Roosendaal")).toBeVisible();
});

test("the quick mode downloads what you paste", async ({ page }) => {
  await open(page, "settings", "?scene=empty&still");
  await page.locator(`[data-setting="${en.settings.quick}"]`).getByRole("switch").click();
  await asks(page, () => paste(page, sintel), ["start", expect.objectContaining({ url: sintel }), usual(bunny), {}]);
});
