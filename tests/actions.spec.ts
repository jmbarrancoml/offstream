import { expect, test, type Locator, type Page } from "@playwright/test";
import { appLink, readAddress } from "../extension/address.js";
import { misplaced } from "./misplaced";
import { paste as pasteText } from "./scenes";

// These tests count the clicks, pastes and keys that the usual tasks need, and fail if one needs more than before.

const bunny = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";

/** Counts each click, each paste and each key. */
class Hand {
  actions = 0;
  constructor(readonly page: Page) {}

  async open(query = "?scene=empty") {
    await this.page.goto(`/${query}`);
    // If the settings have another language, the page reloads to use it.
    await this.page.locator(`html[lang=${query.match(/language=(\w+)/)?.[1] ?? "en"}] nav`).waitFor();
  }
  async click(what: Locator) {
    this.actions++;
    await what.click();
  }
  async press(keys: string) {
    this.actions++;
    await this.page.keyboard.press(keys);
  }
  async paste(text: string) {
    this.actions++;
    await pasteText(this.page, text);
  }
}

const job = (page: Page, group: string) => page.getByRole("region", { name: group }).getByRole("listitem");

test("download a video", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await hand.press("Enter");
  await expect(job(page, "Downloading")).toHaveCount(1);
  expect(hand.actions).toBeLessThanOrEqual(2);
});

test("change the quality", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await hand.click(page.getByRole("button", { name: "1080p60" }));
  await hand.click(page.getByRole("menuitemradio", { name: "720p60" }));
  await expect(page.getByRole("button", { name: "720p60" })).toBeVisible();
  await hand.click(page.getByRole("button", { name: "Download", exact: true }));
  await expect(job(page, "Downloading")).toContainText("170 MB");
  expect(hand.actions).toBeLessThanOrEqual(4);
});

test("save just the audio",async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await hand.click(page.getByRole("button", { name: "the whole video" }));
  await hand.click(page.getByRole("menuitemradio", { name: "Just the audio" }));
  await hand.click(page.getByRole("button", { name: "Download", exact: true }));
  await expect(job(page, "Downloading")).toContainText("10 MB");
  expect(hand.actions).toBeLessThanOrEqual(4);
});

test("retry everything that failed", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("");
  await expect(job(page, "Failed")).toHaveCount(1);
  await hand.click(page.getByRole("button", { name: "Retry all" }));
  await expect(job(page, "Failed")).toHaveCount(0);
  expect(hand.actions).toBeLessThanOrEqual(1);
});

for (const screen of ["Library", "Settings"])
  test(`paste works on every screen: ${screen}`, async ({ page }) => {
    const hand = new Hand(page);
    await hand.open();
    await page.getByRole("button", { name: screen }).click();
    await expect(page.getByRole("searchbox")).toBeFocused();
    await hand.paste(bunny);
    await hand.press("Enter");
    await expect(job(page, "Downloading")).toHaveCount(1);
    expect(hand.actions).toBeLessThanOrEqual(2);
  });

test("a link you copied waits in the field and moves nothing", async ({ page }) => {
  const hand = new Hand(page);
  // The page reads this text instead of the computer's clipboard.
  await page.addInitScript((text) => Object.defineProperty(navigator.clipboard, "readText", { value: async () => text }), "https://vimeo.com/1084537");
  // The downloads are slow so that none finishes during the test and moves the others.
  await hand.open("?speed=0.01");
  const place =() => page.getByRole("region", { name: "Downloading" }).boundingBox();
  await expect(job(page, "Downloading").first()).toBeVisible();
  const before = await place();
  await page.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(page.getByRole("button", { name: "Use it" })).toBeVisible();
  expect(await place()).toEqual(before);
  await hand.press("Enter");
  await expect(page.getByRole("button", { name: "Use it" })).toBeHidden();
  await hand.press("Enter");
  await expect(job(page, "Up next").last()).toContainText("Big Buck Bunny 60fps");
  expect(hand.actions).toBeLessThanOrEqual(2);
});

test("find an option by its name in yt-dlp", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await page.getByRole("button", { name: "More options" }).waitFor();
  for (const [flag, name] of [
    ["--download-sections", "Clips to save"],
    ["--limit-rate", "Speed limit"],
    ["--cookies-from-browser", "Use my session from"],
    ["--split-chapters", "One file per chapter"],
    ["--sponsorblock-remove", "SponsorBlock"],
    ["--geo-verification-proxy", "Proxy"],
  ]) {
    await page.keyboard.press("ControlOrMeta+k");
    await page.keyboard.type(flag);
    await expect(page.getByRole("option", { name })).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toBeHidden();
  }
});

const list = "https://www.youtube.com/playlist?list=open";
const card = (page: Page) => page.getByRole("article");

test("download a list", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(list);
  await hand.press("Enter");
  await expect(job(page, "Up next").first()).toContainText("of 16 in Open movies");
  // One of the 16 isn't public, and you already have another.
  await page.getByRole("button", { name: "Library" }).click();
  await page.getByRole("button", { name: "Downloads" }).click();
  await expect(job(page, "Downloading").or(job(page, "Up next"))).toHaveCount(14);
  expect(hand.actions).toBeLessThanOrEqual(2);
});

test("choose some videos of a list, one with its own quality", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(list);
  await hand.click(card(page).getByRole("button", { name: "Choose videos" }));
  await page.getByRole("button", { name: "14 of 16" }).click();
  await page.getByRole("menuitemradio", { name: "None" }).click();
  const box = (name: string) => card(page).getByRole("checkbox", { name });
  await box("Tears of Steel").click();
  await box("Glass Half").click({ modifiers: ["Shift"] });
  await expect(page.getByRole("button", { name: "5 of 16" })).toBeVisible();
  await page.getByRole("button", { name: "Quality of Glass Half" }).click();
  await page.getByRole("menuitemradio", { name: "Audio" }).click();
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(job(page, "Up next")).toHaveCount(3);
  await expect(job(page, "Up next").last()).toContainText("7 of 16 in Open movies");
});

test("follow a channel from its sentence", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://www.youtube.com/@BlenderOfficial");
  await hand.click(page.getByRole("button", { name: "don’t follow new ones" }));
  await hand.click(page.getByRole("menuitemradio", { name: "Follow new ones", exact: true }));
  await hand.click(page.getByRole("button", { name: "Download", exact: true }));
  await page.getByRole("button", { name: "Following" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: "Blender Studio" })).toBeVisible();
  expect(hand.actions).toBeLessThanOrEqual(4);
});

test("change the rules of a channel", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("");
  await page.getByRole("button", { name: "Following" }).click();
  const channel = page.getByRole("listitem").filter({ hasText: "Blender Studio" });
  await channel.getByRole("button", { name: "the last 20" }).click();
  await page.getByRole("menuitemradio", { name: "The ones from the last 30 days" }).click();
  await expect(channel.getByRole("button", { name: "the last 30 days" })).toBeVisible();
});

test("look for a video with words", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await page.keyboard.type("open movies");
  await hand.press("Enter");
  await card(page).getByRole("checkbox", { name: "Big Buck Bunny" }).click();
  await page.getByRole("button", { name: "Download", exact: true }).click();
  await expect(job(page, "Downloading")).toHaveCount(1);
});

test("leave a download for tonight", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await hand.click(page.getByRole("button", { name: "Choose when" }));
  await hand.click(page.getByRole("menuitem", { name: "Tonight at 2:00" }));
  await expect(job(page, "Up next")).toContainText(/Starts .*2:00/);
  expect(hand.actions).toBeLessThanOrEqual(3);
});

test("a recipe saves the sentence and comes back to it", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  await page.getByRole("button", { name: "the whole video" }).click();
  await page.getByRole("menuitemradio", { name: "Just the audio" }).click();
  await page.getByRole("button", { name: "Recipe" }).click();
  await page.getByRole("menuitem", { name: "Save this as a recipe…" }).click();
  await page.keyboard.type("For the car");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "For the car" })).toBeVisible();
  await page.getByRole("button", { name: "Remove" }).click();

  await hand.paste(bunny);
  await page.getByRole("button", { name: "Recipe" }).click();
  await page.getByRole("menuitemradio", { name: "For the car" }).click();
  await expect(page.getByRole("button", { name: "just the audio" })).toBeVisible();
});

test("a site with a recipe of its own starts with it", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://soundcloud.com/blender/caminandes");
  await expect(card(page).getByRole("button", { name: "MP3" })).toBeVisible();
  await expect(card(page).getByRole("button", { name: "Podcast" })).toBeVisible();
});

test("the options of a video change its sentence", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://www.youtube.com/watch?v=eRsGyueVLvQ");
  await page.getByRole("button", { name: "More options" }).click();
  const options = page.getByRole("complementary", { name: "Options" });
  await options.getByText("Clip", { exact: true }).click();
  await options.getByRole("switch", { name: "One file per chapter" }).click();
  await expect(card(page).getByRole("button", { name: "4 files, one per chapter" })).toBeVisible();
  await options.getByRole("group", { name: "Paid promotion" }).getByText("Cut").click();
  await options.getByText("Audio", { exact: true }).click();
  await options.getByRole("button", { name: "Look it up on MusicBrainz" }).click();
  await expect(options.getByRole("textbox", { name: "Album" })).toHaveValue("Sintel");
  await options.getByText("File", { exact: true }).click();
  await options.getByRole("button", { name: "Channel" }).click();
  await options.getByRole("button", { name: "Title" }).click();
  await expect(options.getByText("Blender - Sintel - Open Movie")).toBeVisible();
});

test("a video that you have says it", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("");
  await hand.paste("https://www.youtube.com/watch?v=eRsGyueVLvQ");
  await expect(card(page)).toContainText("You already have this one");
});

test("the transcript takes the player to the minute", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("");
  await page.getByRole("button", { name: "Library" }).click();
  await page.getByRole("button", { name: "Play Sintel - Open Movie" }).click();
  const player = page.getByRole("dialog");
  await player.getByRole("searchbox").fill("innocent");
  await player.getByRole("button", { name: /innocent blood/ }).click();
  await expect.poll(() => player.locator("video").evaluate((video: HTMLVideoElement) => video.currentTime)).toBeGreaterThanOrEqual(87);
  // The transcript also marks the line that the video is on.
  const current = player.locator("li [aria-current]");
  await expect(current).toContainText("innocent blood");
  await player.getByRole("searchbox").fill("");
  await player.locator("video").evaluate((video: HTMLVideoElement) => void (video.currentTime = 70));
  await expect(current).toContainText("a girl looks for her dragon");
  await page.keyboard.press("Escape");
  await expect(player).toBeHidden();
});

test("a video with a password asks for it", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://vimeo.com/password");
  await expect(card(page).getByLabel("Video password")).toBeVisible();
});

test("a premiere waits in the queue", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://www.youtube.com/watch?v=premiere");
  await hand.click(page.getByRole("button", { name: "Download it when it does" }));
  await expect(job(page, "Downloading")).toHaveCount(1);
  await expect(page.getByRole("article")).toHaveCount(0);
  expect(hand.actions).toBeLessThanOrEqual(2);
});

test("the private mode says it is on", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await page.getByRole("button", { name: "More", exact: true }).click();
  await page.getByRole("menuitemcheckbox", { name: "Private downloads" }).click();
  await expect(page.getByRole("status")).toContainText("Private");
});

test("a page with photos says how many there are", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://www.flickr.com/photos/harbour");
  await expect(card(page)).toContainText("Save the 9 photos to Downloads");
  await hand.press("Enter");
  await expect(job(page, "Downloading")).toHaveCount(1);
});

test("a page that nobody can read gives the video that it loads", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste("https://fake.test/unknown");
  await hand.click(page.getByRole("button", { name: "Look for videos on the page" }));
  await expect(card(page)).toContainText("cdn.fake.test/films/spring/master.m3u8");
  await hand.click(page.getByRole("button", { name: "Use this one" }));
  await expect(card(page).getByRole("button", { name: "Download", exact: true })).toBeVisible();
});

test("a phone sees what it can use", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 780 });
  // A phone opens the page over http, where browsers don't have these.
  await page.addInitScript(() => {
    Reflect.deleteProperty(Crypto.prototype, "randomUUID");
    Reflect.deleteProperty(Navigator.prototype, "clipboard");
  });
  const hand = new Hand(page);
  await hand.open("?scene=empty&phone");
  const bar = await page.locator("nav").boundingBox();
  expect(bar && bar.y > 700 && bar.width === 390).toBe(true);
  await hand.paste(bunny);
  await expect(card(page).getByRole("button", { name: "Download", exact: true })).toBeInViewport();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(390);
  await page.getByRole("button", { name: "Settings" }).click();
  await expect(page.getByText("Default quality")).toBeVisible();
  await expect(page.getByText("Save to", { exact: true })).toHaveCount(0);
});

test("the extension understands the address of the app", () => {
  expect(readAddress("http://192.168.1.20:8765/#key=abc")).toEqual({ origin: "http://192.168.1.20:8765", key: "abc" });
  expect([readAddress(""), readAddress("http://192.168.1.20:8765/"), readAddress("javascript:alert(1)#key=a")]).toEqual([null, null, null]);
  expect(appLink("https://a.test/?a=1&b=2")).toBe("offstream://add?url=https%3A%2F%2Fa.test%2F%3Fa%3D1%26b%3D2");
});

test("Spanish", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("?scene=empty&language=es");
  await expect(page.getByRole("button", { name: "Biblioteca" })).toBeVisible();
  await hand.paste(bunny);
  await expect(card(page)).toContainText("Guardar el vídeo entero");
  await expect(card(page).getByRole("button", { name: "1080p60" })).toBeVisible();
});

test("a comma stays on the line of its word", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("?scene=empty&language=es");
  await hand.paste("https://www.youtube.com/@BlenderOfficial");
  await card(page).getByRole("button", { name: "no seguir los nuevos" }).waitFor();
  for (let width = 380; width <= 900; width += 20) {
    await page.setViewportSize({ width, height: 700 });
    expect((await page.evaluate(misplaced)).loose, `${width} px`).toEqual([]);
  }
});

test("undo a delete", async ({ page }) => {
  const hand = new Hand(page);
  await hand.open("");
  await page.getByRole("button", { name: "Library" }).click();
  const film = page.getByRole("listitem").filter({ hasText: "Sintel - Open Movie" });
  await hand.click(film.getByRole("button", { name: /^(Delete|Remove)/ }));
  await hand.click(film.getByRole("button", { name: "Undo" }));
  await expect(film.getByRole("button", { name: "Show in Finder" })).toBeVisible();
  expect(hand.actions).toBeLessThanOrEqual(2);
});

test("the keyboard is enough", async ({ page, browserName }) => {
  const hand = new Hand(page);
  await hand.open();
  await hand.paste(bunny);
  const quality = page.getByRole("button", { name: "1080p60" });
  await quality.waitFor();
  // The link field has the focus, and the sentence is a few tabs later. On a Mac, Tab skips the buttons unless you turn on
  // "Keyboard navigation" in System Settings. Option and Tab doesn't skip them.
  const next = browserName === "webkit" ? "Alt+Tab" : "Tab";
  for (let i = 0; i < 12 && !(await quality.evaluate((one) => one === document.activeElement)); i++) await page.keyboard.press(next);
  await expect(quality).toBeFocused();
  await page.keyboard.press("Enter");
  // Waits for the menu before it presses the arrow, like a person would.
  await expect(page.getByRole("menuitemradio").first()).toBeFocused();
  // Typing selects the first option that starts with those letters, 720p60.
  await page.keyboard.press("7");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "720p60" })).toBeFocused();
});
