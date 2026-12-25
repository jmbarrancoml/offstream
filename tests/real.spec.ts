import type { Page } from "@playwright/test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { Choice, Engine, Follow, Item, Job, Plan, Settings } from "@/core/types";
import { en as t } from "@/text/en";
import { bunny, plan, settings as pretended, usual } from "../dev/fixture";
import { ownClipboard } from "./asked";
import { Server, expect, test } from "./real";
import { paste } from "./scenes";

// Tests the page with the real core, from the button to the file on the disk. The other interface tests use a fake core.

const at = (name: string) => `https://fake.test/${name}`;
const jobs = (page: Page, group: string) => page.getByRole("region", { name: group }).getByRole("listitem");
const go = (page: Page, screen: string) => page.locator("nav").getByRole("button", { name: screen }).click();
const saved = (page: Page, title: string) => page.getByRole("listitem").filter({ hasText: title });

async function download(page: Page, name: string) {
  await paste(page, at(name));
  await expect(page.getByRole("button", { name: "Download", exact: true })).toBeEnabled();
  await page.keyboard.press("Enter");
}

test("a link ends in a file and in the library", async ({ entered: page, server }) => {
  await download(page, "film");
  await expect(jobs(page, "Finished")).toContainText("film");
  expect(server.files()).toEqual(["film.en.srt", "film.mp4"]);
  await go(page, "Library");
  await expect(saved(page, "film")).toBeVisible();
  // It's still there after a reload.
  await page.reload();
  await go(page, "Library");
  await expect(saved(page, "film")).toBeVisible();
});

test("the choices of the sentence reach yt-dlp", async ({ entered: page, server }) => {
  await paste(page, at("film"));
  await page.getByRole("button", { name: "the whole video" }).click();
  await page.getByRole("menuitemradio", { name: "Just the audio" }).click();
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect.poll(async () => (await server.ask<Job[]>("get_jobs"))[0]?.choice.take).toBe("sound");
  await expect.poll(() => server.log()).toMatch(/ -x --audio-format best /);
});

test("a failure says why, and one press tries again", async ({ entered: page, server }) => {
  await download(page, "private");
  const failed = jobs(page, "Failed");
  await expect(failed).toContainText("private");
  await expect(failed).toContainText(t.trouble.private.title);
  await page.getByRole("button", { name: "Retry all" }).click();
  await expect.poll(() => server.log().match(/^.*ERROR: .*Private video/gm)?.length ?? 0).toBeGreaterThan(1);
  await expect(failed).toHaveCount(1);
});

test("a pause stops it and it goes on where it was", async ({ entered: page, server }) => {
  await download(page, "long");
  const active = jobs(page, "Downloading");
  await expect(active).toContainText("400 bytes of 1 KB");
  await active.getByRole("button", { name: "Pause" }).click();
  await expect(active).toContainText("Paused");
  await active.getByRole("button", { name: "Resume" }).click();
  await expect(jobs(page, "Finished")).toContainText("long", { timeout: 15_000 });
  expect(readFileSync(join(server.videos, "long.mp4"), "utf8")).toBe("video resumed");
});

test("a list goes in with its numbers", async ({ entered: page, server }) => {
  await paste(page, at("list"));
  await expect(page.getByRole("article")).toContainText("Films");
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(jobs(page, "Finished")).toHaveCount(3, { timeout: 15_000 });
  await expect(jobs(page, "Finished").first()).toContainText(/\d of 3 in Films/);
  expect(server.files().filter((name) => name.endsWith(".mp4"))).toHaveLength(3);
});

test("a delete can be undone, and then it goes to the Trash", async ({ entered: page, server }) => {
  await download(page, "film");
  await expect(jobs(page, "Finished")).toHaveCount(1);
  await go(page, "Library");
  const film = saved(page, "film");
  await film.getByRole("button", { name: /^(Delete|Remove)/ }).click();
  await film.getByRole("button", { name: "Undo" }).click();
  expect(server.files()).toContain("film.mp4");
  await film.getByRole("button", { name: /^(Delete|Remove)/ }).click();
  // The countdown to undo stops while the pointer is on the row.
  await page.mouse.move(0, 0);
  await expect.poll(() => server.trashed(), { timeout: 15_000 }).toEqual(["film.en.srt", "film.mp4"]);
  await expect(film).toHaveCount(0);
  expect(server.files()).toEqual([]);
});

test("a new name reaches the files", async ({ entered: page, server }) => {
  await download(page, "film");
  await expect(jobs(page, "Finished")).toHaveCount(1);
  await go(page, "Library");
  await page.getByRole("button", { name: "film", exact: true }).click();
  await page.getByRole("textbox", { name: "Rename" }).fill("Holidays: day 1");
  await page.keyboard.press("Enter");
  await expect.poll(() => server.files()).toEqual(["Holidays - day 1.en.srt", "Holidays - day 1.mp4"]);
});

test("the settings and the queue survive a restart", async ({ entered: page, server }) => {
  await go(page, "Settings");
  await page.getByRole("switch", { name: "Leave emojis out of names" }).click();
  await expect.poll(async () => (await server.ask<Settings>("get_settings")).noEmoji).toBe(true);
  await go(page, "Downloads");
  await download(page, "long");
  await expect(jobs(page, "Downloading")).toContainText("400 bytes of 1 KB");
  await server.stop();
  await server.start();
  // The page connects again on its own when the server is back.
  await expect.poll(async () => (await server.ask<Job[]>("get_jobs"))[0]?.state, { timeout: 15_000 }).toBe("done");
  await expect(jobs(page, "Finished")).toContainText("long", { timeout: 15_000 });
  await go(page, "Settings");
  await expect(page.getByRole("switch", { name: "Leave emojis out of names" })).toBeChecked();
});

/** Follows the list "Films", downloads its three videos and opens Following. */
async function followFilms(page: Page) {
  await page.locator("nav").waitFor();
  await paste(page, at("list"));
  await page.getByRole("button", { name: "don’t follow new ones" }).click();
  await page.getByRole("menuitemradio", { name: "Follow new ones", exact: true }).click();
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await go(page, "Following");
  await expect(saved(page, "Films")).toBeVisible();
}

test("following a list brings its videos", async ({ entered: page, server }) => {
  await followFilms(page);
  await expect.poll(async () => (await server.ask<Follow[]>("get_follows"))[0]?.checked, { timeout: 15_000 }).toBeGreaterThan(0);
  await expect.poll(() => server.files().filter((name) => name.endsWith(".mp4")).length, { timeout: 15_000 }).toBe(3);
});

test("the page asks for its key, and a wrong one opens nothing", async ({ page, server }) => {
  await page.goto(server.address);
  const key = page.getByLabel("This page needs its key");
  await key.fill("wrong");
  await page.getByRole("button", { name: "Open" }).click();
  await expect(key).toBeVisible();
  await expect(key).toHaveValue("");
  await key.fill(server.invitation);
  await page.getByRole("button", { name: "Open" }).click();
  await expect(page.locator("nav")).toBeVisible();
  // The key doesn't stay in the address.
  expect(page.url()).toBe(server.address);
  await page.reload();
  await expect(page.locator("nav")).toBeVisible();
});

test("a phone can take the file with it", async ({ entered: page, server }) => {
  await download(page, "film");
  const [taken] = await Promise.all([page.waitForEvent("download"), jobs(page, "Finished").getByRole("button", { name: "Save to this device" }).click()]);
  expect(taken.suggestedFilename()).toBe("film.mp4");
  expect(readFileSync(await taken.path(), "utf8")).toBe("video");
  expect(existsSync(join(server.videos, "film.mp4"))).toBe(true);
});

/** Clicks something that saves a file, and returns the file's name and text. */
async function takes(page: Page, act: () => Promise<unknown>) {
  const [taken] = await Promise.all([page.waitForEvent("download"), act()]);
  return [taken.suggestedFilename(), readFileSync(await taken.path(), "utf8")];
}

/** Clicks something that asks for a file, and chooses one with this text. */
async function gives(page: Page, name: string, text: string, act: () => Promise<unknown>) {
  const [asked] = await Promise.all([page.waitForEvent("filechooser"), act()]);
  await asked.setFiles({ name, mimeType: "text/plain", buffer: Buffer.from(text) });
}

test("the settings go out in a file and come back", async ({ entered: page, server }) => {
  const press = (row: string) => page.locator(`[data-setting="${row}"]`).getByRole("button").click();
  await go(page, "Settings");
  const [name, text] = await takes(page, () => press(t.settings.export));
  expect(name).toBe("offstream-settings.json");
  expect(JSON.parse(text).noEmoji).toBe(false);
  await gives(page, name, JSON.stringify({ ...JSON.parse(text), noEmoji: true }), () => press(t.settings.import));
  await expect.poll(async () => (await server.ask<Settings>("get_settings")).noEmoji).toBe(true);
  await expect(page.getByRole("switch", { name: t.settings.noEmoji })).toBeChecked();

  await go(page, "Downloads");
  await download(page, "private");
  await expect(jobs(page, "Failed")).toHaveCount(1);
  await go(page, "Settings");
  const log = await takes(page, () => press(t.settings.log));
  expect(log[0]).toBe("log.txt");
  expect(log[1]).toContain(at("private"));
});

async function openLinks(page: Page) {
  await page.getByRole("button", { name: t.field.more, exact: true }).click();
  await page.getByRole("menuitem", { name: t.field.file }).click();
}

test("links and channels come from a file of the phone", async ({ entered: page, server }) => {
  await gives(page, "links.txt", ["film", "one", "two"].map(at).join("\n"), () => openLinks(page));
  await expect(page.getByRole("article")).toContainText("3 videos");
  await go(page, "Following");
  await gives(page, "subscriptions.csv", "Channel Id,Channel Url,Channel Title\nUCaaa,http://www.youtube.com/channel/UCaaa,Films of mine\n", () => page.getByRole("button", { name: t.following.file }).click());
  await expect(saved(page, "Films of mine")).toBeVisible();
  expect((await server.ask<Follow[]>("get_follows")).map((one) => one.url)).toEqual(["https://www.youtube.com/channel/UCaaa"]);
});

test("a file that isn't what it should be says so", async ({ page, server }) => {
  await page.goto(server.invitation);
  await gives(page, "empty.txt", "nothing in here", () => openLinks(page));
  await expect(page.getByRole("alert")).toContainText(t.field.fileEmpty);
  await go(page, "Settings");
  await gives(page, "broken.json", "this isn't one", () => page.locator(`[data-setting="${t.settings.import}"]`).getByRole("button").click());
  await expect(page.getByRole("alert")).toHaveCount(2);
  expect((await server.ask<Settings>("get_settings")).ownYtdlp).not.toBeNull();
});

test("a phone plays what it finds, and opens it outside", async ({ page, server, context }) => {
  await context.route("https://fake.test/**", (route) => route.fulfill({ body: "the page of the film" }));
  await ownClipboard(page, at("film"));
  await page.goto(server.invitation);
  await page.getByRole("button", { name: t.empty.paste, exact: true }).click();
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(jobs(page, "Finished")).toHaveCount(1);
  await go(page, "Library");
  const [{ id }] = await server.ask<Item[]>("get_library");
  const opens = async (act: () => Promise<unknown>) => {
    const [other] = await Promise.all([context.waitForEvent("page"), act()]);
    return other;
  };

  const more = page.getByRole("button", { name: `${t.library.more}, film` });
  await more.click();
  const source = await opens(() => page.getByRole("menuitem", { name: t.library.source }).click());
  await expect.poll(() => source.url()).toBe(at("film"));

  const played = page.waitForResponse((answer) => answer.url().includes(`/file/${id}.mp4`));
  await page.getByRole("button", { name: t.player.play("film") }).click();
  expect((await played).ok()).toBe(true);
  const player = page.getByRole("dialog");
  // The fake video is a text of five letters, so the player shows an error.
  await expect(player).toContainText(t.player.cant);
  const outside = context.waitForEvent("request", (asked) => asked.url().includes(`/file/${id}.mp4`) && asked.isNavigationRequest());
  await player.getByText(t.player.outside).last().click();
  // The address has the files key, and not the main one.
  expect((await outside).url()).not.toContain(server.key);
});

test("a podcast app gets its address, also without https", async ({ page, server }) => {
  // A phone opens the page over http, where browsers don't have the clipboard.
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", { value: undefined });
    document.execCommand = () => Boolean(Object.assign(window, { copied: (document.activeElement as HTMLTextAreaElement).value }));
  });
  await page.goto(server.invitation);
  await followFilms(page);
  await expect.poll(async () => (await server.ask<Item[]>("get_library")).length, { timeout: 15_000 }).toBe(3);
  await page.getByRole("button", { name: `${t.library.more}, Films` }).click();
  await page.getByRole("menuitem", { name: t.following.podcast }).click();
  await expect(page.getByText(t.following.podcastCopied)).toBeVisible();
  const address = await page.evaluate(() => (window as unknown as { copied: string }).copied);
  const feed = await (await fetch(address)).text();
  expect(feed).toContain("<title>Films</title>");
  const [, episode] = feed.match(/<enclosure url="([^"]+)"/)!;
  expect(await (await fetch(episode.replaceAll("&amp;", "&"))).text()).toBe("video");
});

test("two pages see the same thing at the same time", async ({ entered: page, server, context }) => {
  const other = await context.newPage();
  await other.goto(server.invitation);
  await download(page, "film");
  await expect(jobs(other, "Finished")).toContainText("film");
  const [item] = await server.ask<Item[]>("get_library");
  await server.ask("rename", { id: item.id, name: "Mine" });
  await go(other, "Library");
  await expect(saved(other, "Mine")).toBeVisible();
});

test("the fake core behaves like the real one", async ({ server }) => {
  // These settings depend on the computer, so it doesn't compare them.
  const own = { folder: "", remote: null, recipes: [], ownYtdlp: null, ownFfmpeg: null, browser: "" };
  expect({ ...pretended, ...own }).toEqual({ ...(await server.ask<Settings>("get_settings")), ...own });
  expect((await server.ask<Engine>("get_engine")).state).toBe("ready");

  const changes: Partial<Choice>[] = [{}, { height: 720 }, { height: 1 }, { take: "sound" }, { take: "sound", soundFormat: "mp3" }, { prefer: "quality" }, { prefer: "small", height: 1080 }, { clips: [{ from: 10, to: 73.5 }] }, { target: "gif" }, { target: "editing" }, { container: "mkv" }];
  for (const change of changes) {
    const choice = { ...usual(bunny), ...change };
    const real = await server.ask<Plan>("plan", { probe: bunny, choice });
    const mine = plan(bunny, choice);
    const short = (one: Plan) => ({ picture: one.picture?.format, sounds: one.sounds.map((sound) => sound.format), ext: one.ext, out: one.out, qualities: one.qualities.map(({ height, fps }) => [height, fps]) });
    expect(short(mine), JSON.stringify(change)).toEqual(short(real));
    // The fake core doesn't calculate the size of a conversion.
    if (!change.soundFormat && !change.target) expect(Math.abs((mine.bytes ?? 0) / (real.bytes ?? 0) - 1), `the size of ${JSON.stringify(change)}`).toBeLessThan(0.01);
  }
});

test("a yt-dlp that doesn't work says so instead of hanging", async ({ page }) => {
  const server = await Server.open({ ownYtdlp: "/usr/bin/false" });
  try {
    expect((await server.ask<Engine>("get_engine")).state).toBe("failed");
    await page.goto(server.invitation);
    await expect(page.getByText(t.trouble.engine.title)).toBeVisible();
  } finally {
    await server.close();
  }
});
