import type { Page } from "@playwright/test";
import type { Text } from "@/text/en";

/** Pastes a text where the focus is, without using the computer's clipboard. */
export async function paste(page: Page, text: string) {
  await page.evaluate((value) => {
    const data = new DataTransfer();
    data.setData("text", value);
    (document.activeElement ?? document.body).dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
  }, text);
}

const sintel = "https://www.youtube.com/watch?v=eRsGyueVLvQ";
const button = (page: Page, name: string, exact = true) => page.getByRole("button", { name, exact }).first();
const read = (page: Page, t: Text) => button(page, t.draft.options).waitFor();

async function draft(page: Page, t: Text) {
  await paste(page, sintel);
  await read(page, t);
}

const tab = (name: keyof Text["details"]["tabs"]) => async (page: Page, t: Text) => {
  await draft(page, t);
  await button(page, t.draft.options).click();
  await page.locator("aside").getByText(t.details.tabs[name], { exact: true }).first().click();
};

const screen = (name: keyof Text["nav"]) => (page: Page, t: Text) => page.locator("nav").getByRole("button", { name: t.nav[name] }).click();

type Scene = { empty?: boolean; go: (page: Page, t: Text) => Promise<void> };

/** The screens of the app with some content, and how to open each one. */
export const scenes: Record<string, Scene> = {
  downloads: { go: draft },
  empty: { empty: true, go: async () => {} },
  quality: {
    go: async (page, t) => {
      await draft(page, t);
      await button(page, "1080p60").click();
    },
  },
  several: {
    empty: true,
    go: async (page, t) => {
      await paste(page, `${sintel}\nhttps://example.com/private\nhttps://example.com/drm`);
      await read(page, t);
      await page.getByText(t.trouble.protected.title).waitFor();
    },
  },
  picture: { go: tab("picture") },
  sound: { go: tab("sound") },
  text: { go: tab("text") },
  clip: {
    go: async (page, t) => {
      await tab("clip")(page, t);
      await button(page, t.details.clipFirst).click();
    },
  },
  file: { go: tab("file") },
  list: {
    empty: true,
    go: async (page, t) => {
      await paste(page, "https://www.youtube.com/playlist?list=open");
      await read(page, t);
      await button(page, t.list.show).click();
    },
  },
  words: {
    empty: true,
    go: async (page, t) => {
      await page.getByRole("textbox", { name: t.field.label }).fill("open movies");
      await page.keyboard.press("Enter");
      await read(page, t);
    },
  },
  finder: {
    empty: true,
    go: async (page, t) => {
      await paste(page, "https://fake.test/unknown");
      await page.getByText(t.trouble.unsupported.title).waitFor();
      // A phone can't look inside another page.
      if (page.url().includes("phone")) return;
      await button(page, t.finder.open).click();
      await button(page, t.finder.use).waitFor();
    },
  },
  library: { go: screen("library") },
  space: {
    go: async (page, t) => {
      await screen("library")(page, t);
      await button(page, t.library.more).click();
      await page.getByRole("menuitemcheckbox", { name: t.library.space }).click();
    },
  },
  player: {
    go: async (page, t) => {
      await screen("library")(page, t);
      await button(page, t.player.play("Sintel - Open Movie"), false).click();
    },
  },
  following: {
    go: async (page, t) => {
      await screen("following")(page, t);
      await button(page, t.following.rules).click();
    },
  },
  settings: { go: screen("settings") },
  notices: {
    go: async (page, t) => {
      await screen("settings")(page, t);
      await page.getByRole("region", { name: t.settings.sections.notices }).scrollIntoViewIfNeeded();
    },
  },
  /** The first start, while the app downloads yt-dlp. */
  installing: {
    empty: true,
    go: async (page, t) => {
      await page.evaluate(() => window.pretend.engine.set({ ...window.pretend.engine.get(), state: "installing", progress: 0.4 }));
      // A narrow window doesn't show it.
      await page.getByText(t.engine.installing).waitFor({ state: "attached" });
    },
  },
  wrong: {
    go: async (page, t) => {
      // The event that the browser sends when a call to the core fails. This way the page itself doesn't log an error.
      await page.evaluate(() => window.dispatchEvent(new PromiseRejectionEvent("unhandledrejection", { promise: Promise.resolve(), reason: { kind: "folder", detail: "The disk isn't there" } })));
      await page.getByRole("alert").filter({ hasText: t.trouble.folder.title }).waitFor();
    },
  },
  search: {
    go: async (page, t) => {
      await draft(page, t);
      await page.keyboard.press("ControlOrMeta+k");
      await page.keyboard.type("--embed");
    },
  },
};
