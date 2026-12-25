import { expect, test, type Locator, type Page } from "@playwright/test";
import type { Notice, Settings } from "@/core/types";
import { en } from "@/text/en";
import { settings } from "../dev/fixture";
import { asked, asks, copied, ownClipboard, touched, walk, type Step } from "./asked";

// Each row of the settings, with the only thing that it changes. The last tests fail when a row, or a setting
// of the core, has no step here.

type Row = Step<Settings> & { row: string };

const say = en.settings;
const rowOf = (page: Page, label: string) => page.locator(`[data-setting="${label}"]`);
const step = (row: string, what: string, act: (row: Locator) => Promise<unknown>, gives: Partial<Settings>): Row => ({ row, does: `${row}: ${what}`, act: (page) => act(rowOf(page, row)), gives });

/** Turns a switch around, and leaves it as it was. */
function flip(row: string, key: keyof Settings): Row[] {
  const on = settings[key] as boolean;
  return [!on, on].map((next) => step(row, `${next}`, (one) => one.getByRole("switch").click(), { [key]: next }));
}

/** All the answers of a list, and at the end the first one, which is there from the start. */
function each<K extends keyof Settings>(row: string, key: K, answers: [label: string, value: Settings[K]][]): Row[] {
  const [first, ...rest] = answers;
  return [...rest, first].map(([label, value]) => step(row, label, (one) => one.getByRole("combobox").selectOption({ label }), { [key]: value }));
}

/** The same, for the ones with their answers in a row. */
const segments = <K extends keyof Settings>(row: string, key: K, answers: [label: string, value: Settings[K]][]): Row[] =>
  [...answers.slice(1), answers[0]].map(([label, value]) => step(row, label, (one) => one.getByText(label, { exact: true }).click(), { [key]: value }));

const named = <T extends string>(names: Record<T, string>) => (Object.entries(names) as [T, string][]).map(([value, label]): [string, T] => [label, value]);

const place = (row: string, key: keyof Settings, chosen: string): Row[] => [
  step(row, "choose", (one) => one.getByRole("button", { name: say.chooseFile }).click(), { [key]: chosen }),
  step(row, "remove", (one) => one.getByRole("button", { name: say.clear }).click(), { [key]: null }),
];

const write = (row: string, text: string, gives: Partial<Settings>) =>
  step(row, `write “${text}”`, async (one) => {
    await one.getByRole("textbox").fill(text);
    await one.getByRole("textbox").press("Enter");
  }, gives);

const press = (row: string, name: string, gives: Partial<Settings>) => step(row, name, (one) => one.getByRole("button", { name, exact: true }).click(), gives);

const [podcast] = settings.recipes;
const topic: Notice = { kind: "ntfy", to: "https://ntfy.sh/mine", chat: "", grouped: true };
const bot: Notice = { kind: "telegram", to: "123:abc", chat: "42", grouped: true };
const { remote } = settings;

const addNotice = ({ kind, to, chat }: Notice) => async (row: Locator) => {
  await row.getByRole("combobox").selectOption(kind);
  await row.getByRole("textbox", { name: say.noticeTo[kind] }).or(row.getByLabel(say.noticeTo[kind], { exact: true })).fill(to);
  if (chat) await row.getByRole("textbox", { name: say.noticeChat }).fill(chat);
  await row.getByRole("button", { name: say.accountAdd }).click();
};

const rows: Row[] = [
  step(say.folder, "choose", (row) => row.getByRole("button", { name: say.chooseFile }).click(), { folder: "/Users/me/Movies" }),
  ...each(say.height, "height", [[en.quality.best, null], ["2160p", 2160], ["1440p", 1440], ["1080p", 1080], ["720p", 720], ["480p", 480]]),
  ...each(en.details.prefer, "prefer", named(en.details.preferItem)),
  ...flip(say.quick, "quick"),
  write(say.template, "{title}", { template: "{title}" }),
  step(
    say.template,
    "add a piece",
    async (row) => {
      await row.getByRole("button", { name: en.details.pieces.id }).click();
      // You can go on writing after it.
      await expect(row.getByRole("textbox")).toBeFocused();
    },
    { template: "{title} - {id}" },
  ),
  write(say.template, "", { template: null }),
  ...flip(say.noEmoji, "noEmoji"),
  ...each(en.details.sort, "sort", named(en.details.sortItem)),
  ...each(en.details.date, "date", named(en.details.dateItem)),
  ...flip(say.offerClipboard, "offerClipboard"),

  write("Podcast", "soundcloud.com,  youtube.com/@Blender ,", { recipes: [{ ...podcast, sites: ["soundcloud.com", "youtube.com/@Blender"] }] }),
  press("Podcast", say.recipeRemove, { recipes: [] }),

  press(say.hours, say.hoursOf(1, 7), { hours: [1, 7] }),
  step(say.hours, "from 23:00", (row) => row.getByRole("combobox").first().selectOption("23:00"), { hours: [23, 7] }),
  step(say.hours, "to 6:00", (row) => row.getByRole("combobox").last().selectOption("6:00"), { hours: [23, 6] }),
  press(say.hours, say.hoursAny, { hours: null }),
  ...[1, 3, 12, 24, 6].map((hours) => step(say.followEvery, `${hours}`, (row) => row.getByRole("combobox").selectOption({ label: say.everyHours(hours) }), { followEvery: hours })),

  ...[1, 3, 4, 6, 2].map((parallel) => step(say.parallel, `${parallel}`, (row) => row.getByText(`${parallel}`, { exact: true }).click(), { parallel })),
  ...[500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 25_000_000, null].map((limit, i, all) => step(say.limit, `${limit}`, (row) => row.getByRole("combobox").selectOption({ index: (i + 1) % all.length }), { limit })),
  ...[5, 15, 30, 60, 0].map((pause, i, all) => step(say.pause, `${pause}`, (row) => row.getByRole("combobox").selectOption({ index: (i + 1) % all.length }), { pause })),
  ...flip(say.lowPriority, "lowPriority"),
  write(say.proxy, "socks5://127.0.0.1:1080", { proxy: "socks5://127.0.0.1:1080" }),
  ...segments(say.proxyUse, "proxyUse", named(say.proxyUseItem)),
  write(say.proxySites, "bbc.co.uk, zdf.de", { proxySites: ["bbc.co.uk", "zdf.de"] }),
  write(say.proxy, "", { proxy: null }),
  ...segments(say.ip, "ip", named(say.ipItem)),

  ...each(say.browser, "browser", [[say.browserNone, "none"], ["Safari", "safari"], ["Chrome", "chrome"], ["Firefox", "firefox"], ["Brave", "brave"], ["Edge", "edge"]]),
  ...place(say.cookies, "cookiesFile", "/Users/me/cookies.txt"),
  step(
    say.accounts,
    "add",
    async (row) => {
      await row.getByLabel(say.accountSite).fill("https://www.vimeo.com/login");
      await row.getByLabel(say.accountUser).fill(" jo ");
      await row.getByLabel(say.accountPassword).fill("a test");
      await row.getByRole("button", { name: say.accountAdd }).click();
    },
    { accounts: [{ site: "vimeo.com", user: "jo" }] },
  ),
  press(say.accounts, say.clear, { accounts: [] }),
  ...flip(say.netrc, "netrc"),

  ...flip(say.notify, "notify"),
  step(say.noticeAdd, "ntfy", addNotice(topic), { notices: [topic] }),
  step(say.noticeAdd, "telegram", addNotice(bot), { notices: [topic, bot] }),
  step(say.noticeKind.telegram, "one for each file", (row) => row.getByRole("switch").click(), { notices: [topic, { ...bot, grouped: false }] }),
  press(say.noticeKind.ntfy, say.clear, { notices: [{ ...bot, grouped: false }] }),
  press(say.noticeKind.telegram, say.clear, { notices: [] }),

  ...segments(say.channel, "channel", named(say.channelItem)),
  ...place(say.ownYtdlp, "ownYtdlp", "/Users/me/cookies.txt"),
  ...place(say.ownFfmpeg, "ownFfmpeg", "/Users/me/cookies.txt"),
  ...place(say.plugins, "plugins", "/Users/me/Movies"),

  step(say.remote, "on", (row) => row.getByRole("switch", { name: say.remote }).click(), { remote: { ...remote, on: true } }),
  step(say.remote, "network", (row) => row.getByRole("switch", { name: say.remoteNetwork }).click(), { remote: { ...remote, on: true, network: true } }),
  write(say.remote, "9000", { remote: { ...remote, on: true, network: true, port: 9000 } }),
  press(say.remote, say.remoteKey, { remote: { on: true, network: true, port: 9000, key: "" } }),
  step(say.remote, "off", (row) => row.getByRole("switch", { name: say.remote }).click(), { remote: { on: false, network: true, port: 9000, key: "" } }),

  ...segments(say.theme, "theme", named(say.themeItem)),
  ...segments(say.text, "text", [[say.textItem.normal, "normal"], [say.textItem.small, "small"], [say.textItem.large, "large"]]),
  ...flip(say.compact, "compact"),
  ...segments(say.language, "language", [[say.languageItem.system, "system"], [say.languageItem.en, "en"]]),

  ...flip(say.dock, "dock"),
  ...flip(say.menuBar, "menuBar"),
  ...flip(say.atLogin, "atLogin"),
  ...flip(say.awake, "awake"),
  ...place(say.backup, "backup", "/Users/me/Movies"),
];

/** The rows with a button that does something and changes no setting. */
const actions: [row: string, button: string, call: string][] = [
  [say.version, say.update, "updateEngine"],
  [say.version, say.back("2026.11.23"), "previousEngine"],
  [say.log, say.chooseFile, "exportLog"],
  [say.export, say.chooseFile, "exportSettings"],
  [say.import, say.chooseFile, "importSettings"],
  [say.reset, say.resetDo, "resetSettings"],
];

async function open(page: Page, query = "?scene=empty") {
  await page.goto(`/${query}`);
  await page.locator("nav").getByRole("button", { name: en.nav.settings }).click();
  await rowOf(page, say.folder).waitFor();
}

// In three parts, so they run at the same time. Each one starts with the settings of the start.
const cuts = [0, rows.findIndex(({ row }) => row === say.hours), rows.findIndex(({ row }) => row === say.browser), rows.findIndex(({ row }) => row === say.channel), rows.length];
for (const [i, from] of cuts.slice(0, -1).entries())
  test(`each setting changes only what it says, from “${rows[from].row}”`, async ({ page }) => {
    test.slow();
    await open(page);
    await walk<Settings>(page, "save", 1, settings, rows.slice(from, cuts[i + 1]));
  });

test("the buttons that aren't a setting", async ({ page }) => {
  await open(page);
  for (const [row, button, call] of actions) await asks(page, () => rowOf(page, row).getByRole("button", { name: button, exact: true }).click(), [call]);
});

test("no row is left without a step", async ({ page }) => {
  await open(page);
  const shown = await page.locator("[data-setting]").evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.setting!));
  // This one only tells whether gallery-dl is there.
  const known = new Set([...rows.map(({ row }) => row), ...actions.map(([row]) => row), say.gallery]);
  expect(shown.filter((label) => !known.has(label))).toEqual([]);
});

test("no setting of the core is left without a control", () => {
  expect(touched(rows)).toEqual(Object.keys(settings).sort());
});

test("the look changes at once", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "light" });
  await open(page, "");
  const html = page.locator("html");
  await rowOf(page, say.theme).getByText(say.themeItem.dark).click();
  await expect(html).toHaveClass(/dark/);
  await rowOf(page, say.theme).getByText(say.themeItem.system).click();
  await expect(html).not.toHaveClass(/dark/);
  await page.emulateMedia({ colorScheme: "dark" });
  await expect(html).toHaveClass(/dark/);
  await rowOf(page, say.theme).getByText(say.themeItem.light).click();
  await expect(html).not.toHaveClass(/dark/);

  const size = () => page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize));
  const normal = await size();
  await rowOf(page, say.text).getByText(say.textItem.large).click();
  await expect.poll(size).toBeGreaterThan(normal);
  await rowOf(page, say.text).getByText(say.textItem.small).click();
  await expect.poll(size).toBeLessThan(normal);

  await rowOf(page, say.compact).getByRole("switch").click();
  await page.locator("nav").getByRole("button", { name: en.nav.library }).click();
  await expect(page.getByRole("button", { name: en.player.play("Sintel - Open Movie") })).toHaveCount(0);
});

test("an account keeps its password out of the settings", async ({ page }) => {
  await open(page);
  const row = rowOf(page, say.accounts);
  // Without the password there is nothing to add.
  await row.getByLabel(say.accountSite).fill("vimeo.com");
  await row.getByLabel(say.accountUser).fill("jo");
  await row.getByRole("button", { name: say.accountAdd }).click();
  await row.getByLabel(say.accountPassword).fill("a test");
  await asks(page, () => row.getByRole("button", { name: say.accountAdd }).click(), ["savePassword", "vimeo.com", "a test"]);
  await expect(row.getByLabel(say.accountPassword)).toHaveValue("");
  await expect.poll(async () => (await asked(page, "save")).length).toBe(1);
  expect(JSON.stringify(await asked(page, "save"))).not.toContain("a test");
  await asks(page, () => row.getByRole("button", { name: say.clear }).click(), ["savePassword", "vimeo.com", ""]);
});

test("a notice can be tried", async ({ page }) => {
  await open(page);
  await addNotice(topic)(rowOf(page, say.noticeAdd));
  await asks(page, () => rowOf(page, say.noticeKind.ntfy).getByRole("button", { name: say.noticeTest }).click(), ["testNotice", topic]);
  const message = page.getByRole("status").filter({ hasText: say.noticeWorks });
  await expect(message).toBeVisible();
  await message.getByRole("button", { name: en.player.close }).click();
  await expect(message).toBeHidden();
  // Telegram needs to know the chat.
  const row = rowOf(page, say.noticeAdd);
  await expect(row.getByLabel(say.noticeTo.ntfy)).toHaveAttribute("type", "text");
  await row.getByRole("combobox").selectOption("telegram");
  // Whoever has the token of a bot can write as it.
  await expect(row.getByLabel(say.noticeTo.telegram)).toHaveAttribute("type", "password");
  await row.getByLabel(say.noticeTo.telegram).fill("123:abc");
  await row.getByRole("button", { name: say.accountAdd }).click();
  await expect(rowOf(page, say.noticeKind.telegram)).toHaveCount(0);
});

test("the address for the phone", async ({ page }) => {
  await ownClipboard(page);
  await open(page);
  const row = rowOf(page, say.remote);
  await row.getByRole("switch", { name: say.remote }).click();
  await expect(row).toContainText("http://127.0.0.1:8765/#key=a1b2c3");
  await row.getByRole("switch", { name: say.remoteNetwork }).click();
  await expect(row).toContainText("http://192.168.1.20:8765/#key=a1b2c3");
  await row.getByRole("button", { name: say.remoteCopy }).click();
  await expect.poll(() => copied(page)).toBe("http://192.168.1.20:8765/#key=a1b2c3");
  // The ports below 1024 are of the system, and above 65535 there are none.
  const { length } = await asked(page, "save");
  for (const port of ["80", "70000", "x"]) await write(say.remote, port, {}).act(page);
  expect((await asked(page, "save")).length).toBe(length);
});

test("says whether it can save photos", async ({ page }) => {
  await open(page);
  const row = rowOf(page, say.gallery);
  await expect(row).toContainText(say.galleryNone);
  await page.evaluate(() => window.pretend.engine.set({ ...window.pretend.engine.get(), gallery: "1.30.2" }));
  await expect(row).toContainText("gallery-dl 1.30.2");
  await expect(row).not.toContainText(say.galleryNone);
});

test("look for a setting", async ({ page }) => {
  await open(page);
  const field = page.getByRole("searchbox", { name: say.search });
  for (const [words, row] of [["speed", say.limit], ["--limit-rate", say.limit], ["telegram", say.noticeAdd], ["dark", say.theme]]) {
    await field.fill(words);
    await expect(rowOf(page, row)).toBeVisible();
    await expect(rowOf(page, say.folder)).toHaveCount(0);
  }
  await field.fill("nothing like this");
  await expect(page.getByText(say.none("nothing like this"))).toBeVisible();
});

test("a phone sees no setting of the computer", async ({ page }) => {
  await page.goto("/?scene=empty&phone");
  await page.locator("nav").getByRole("button", { name: en.nav.settings }).click();
  await rowOf(page, say.height).waitFor();
  for (const label of [say.folder, say.browser, say.cookies, say.ownYtdlp, say.ownFfmpeg, say.plugins, say.remote, say.atLogin, say.backup]) await expect(rowOf(page, label), label).toHaveCount(0);
});
