import { expect, test, type Page } from "@playwright/test";
import type { Choice, Extra, SoundFormat, Tags } from "@/core/types";
import { en } from "@/text/en";
import { bunny, usual } from "../dev/fixture";
import { asked, asks, copied, ownClipboard, touched, walk, type Step } from "./asked";
import { paste } from "./scenes";

// Changes each word of the sentence and each option on the right, and checks that only that one changes.
// The last test fails if a field of the core's choice has no control here.

type Act = Step<Choice>["act"];
type Steps = Step<Choice>[];

const say = en.details;
const sintel = "https://www.youtube.com/watch?v=eRsGyueVLvQ";
const playlist = "https://www.youtube.com/playlist?list=open";

const card = (page: Page) => page.getByRole("article");
const panel = (page: Page) => page.getByRole("complementary", { name: say.title });
const download = (page: Page) => card(page).getByRole("button", { name: en.draft.download, exact: true });

async function open(page: Page, link: string) {
  await page.goto("/?scene=empty&still");
  await page.locator("nav").waitFor();
  await paste(page, link);
  await download(page).waitFor();
}

const step = (does: string, act: Act, gives: Partial<Choice>): Steps[number] => ({ does, act, gives });

/** Clicks a word of the sentence and then the option that starts with a text. */
const word = (now: string, answer: string, gives: Partial<Choice>) => step(`${now} → ${answer}`, (page) => turn(page, now, answer), gives);

/** An option can have its size or its type after the name. */
const starting = (text: string) => new RegExp(`^${text.replace(/[()]/g, "\\$&")}`);

async function turn(page: Page, now: string, answer: string) {
  await card(page).getByRole("button", { name: now, exact: true }).click();
  await page.locator("[popover]:popover-open").locator("[role^=menuitem]").filter({ hasText: starting(answer) }).first().click();
}

/** Opens the menu of a word and checks which options are selected. */
async function marks(page: Page, now: string, ...answers: string[]) {
  await card(page).getByRole("button", { name: now, exact: true }).click();
  await expect(page.locator("[popover]:popover-open [aria-checked=true]"), now).toHaveText(answers.map(starting));
  await page.keyboard.press("Escape");
}

const pick = (group: string, answer: string): Act => (page) => panel(page).getByRole("group", { name: group, exact: true }).getByText(answer, { exact: true }).click();
const flip = (name: string, key: keyof Choice, on = true) => step(`${name}, ${on}`, (page) => panel(page).getByRole("switch", { name }).click(), { [key]: on });
const tick = (name: string, gives: Partial<Choice>) => step(`tick ${name}`, (page) => panel(page).getByRole("checkbox", { name }).click(), gives);
const press = (name: string, gives: Partial<Choice>) => step(`press ${name}`, (page) => panel(page).getByRole("button", { name, exact: true }).first().click(), gives);
const write = (name: string, text: string, gives: Partial<Choice>) =>
  step(`write “${text}” in ${name}`, async (page) => {
    const field = panel(page).getByRole("textbox", { name, exact: true }).first();
    await field.fill(text);
    await field.press("Enter");
  }, gives);

/** The same, but it clicks outside instead of pressing Enter. */
const leave = (name: string, text: string, gives: Partial<Choice>) =>
  step(`write “${text}” in ${name} and leave`, async (page) => {
    const field = panel(page).getByRole("textbox", { name, exact: true }).first();
    await field.fill(text);
    await field.blur();
  }, gives);

/** Chooses each option of a control. It ends with the first one, which was the default. */
function each(key: keyof Choice, group: string, answers: Record<string, string>): Steps {
  const [first, ...rest] = Object.entries(answers);
  return [...rest, first].map(([value, label]) => step(`${group}: ${label}`, pick(group, label), { [key]: value }));
}

const sentence: Steps = [
  word(en.take.video, en.take.soundItem, { take: "sound" }),
  ...(["mp3", "m4a", "opus", "flac", "wav", "original"] satisfies SoundFormat[]).map((format, i, all) => word(en.soundFormat.name[all.at(i - 1)!], en.soundFormat.item[format], { soundFormat: format })),
  word(en.take.sound, en.take.bothItem, { take: "both" }),
  word(en.take.both, en.take.extrasItem, { take: "extras", extras: ["description", "cover"] }),
  // Going back to the video removes the two extras that it had added.
  word(en.take.extras, en.take.videoItem, { take: "video", extras: [] }),
  word("1080p60", "720p60", { height: 720 }),
  word("720p60", "1080p60", { height: 1080 }),
  word(en.sound.original, "Spanish", { languages: ["es"] }),
  word("Spanish audio", "English, original", { languages: [] }),
  word(en.subtitles.none, "English", { subtitles: { languages: ["en"], place: "inside" } }),
  word("English subtitles", en.subtitles.noneItem, { subtitles: null }),
  word(en.chapters.one, en.chapters.splitItem(4), { split: true }),
  word(en.chapters.split(4), en.chapters.oneItem, { split: false }),
  word("Downloads", en.folder.choose, { folder: "/Users/me/Movies" }),
  word("Movies", "Downloads", { folder: "/Users/me/Downloads" }),
  word(en.recipe.none, "Podcast", { take: "sound", soundFormat: "mp3", even: true, height: null, recipe: "podcast" }),
  word("Podcast", en.recipe.usual, { take: "video", soundFormat: "original", even: false, recipe: null }),
];

const live: Steps = [word(en.start.now, en.start.firstItem, { fromStart: true }), word(en.start.first, en.start.nowItem, { fromStart: false })];

const ofList: Steps = [
  word("video", "Audio", { take: "sound" }),
  word("audio", "Text and thumbnails", { take: "extras", extras: ["description", "cover"] }),
  word("text and thumbnails", "Video and audio", { take: "both", extras: [] }),
  word("separate video and audio", "Video", { take: "video" }),
  word(en.quality.bestOf, "720p", { height: 720 }),
  word("720p", en.quality.best, { height: null }),
  word(en.subtitles.none, "English", { subtitles: { languages: ["en"], place: "inside" } }),
  word("English subtitles", en.subtitles.noneItem, { subtitles: null }),
  word(en.number.on, en.number.offItem, { number: false }),
  word(en.number.off, en.number.onItem, { number: true }),
  word(en.folder.ofList("Downloads"), "Downloads", { sort: "none" }),
  word("Downloads", en.folder.ofListItem, { sort: "list" }),
];

const strip: Steps = [
  step("the end, a second less", (page) => page.getByRole("slider", { name: en.draft.clipTo }).press("ArrowLeft"), { clips: [{ from: 0, to: 887 }] }),
  step("the end, ten seconds less", (page) => page.getByRole("slider", { name: en.draft.clipTo }).press("Shift+ArrowLeft"), { clips: [{ from: 0, to: 877 }] }),
  step("the end, a tenth more", (page) => page.getByRole("slider", { name: en.draft.clipTo }).press("Alt+ArrowRight"), { clips: [{ from: 0, to: 877.1 }] }),
  step("the start, a second more", (page) => page.getByRole("slider", { name: en.draft.clipFrom }).press("ArrowRight"), { clips: [{ from: 1, to: 877.1 }] }),
  step("the start can't pass the end", (page) => page.getByRole("slider", { name: en.draft.clipFrom }).press("End"), { clips: [{ from: 876.1, to: 877.1 }] }),
  step("the start, at the beginning", (page) => page.getByRole("slider", { name: en.draft.clipFrom }).press("Home"), { clips: [{ from: 0, to: 877.1 }] }),
  step("the end, at the end, is the whole video", (page) => page.getByRole("slider", { name: en.draft.clipTo }).press("End"), { clips: [] }),
];

const picture: Steps = [
  ...each("prefer", say.prefer, say.preferItem),
  ...each("target", say.target, say.targetItem),
  ...each("shape", say.shape, say.shapeItem),
  ...each("container", say.container, say.containerItem),
  step("an exact format", pick(say.formats, "720p60 H.264 MP4"), { format: "298" }),
  step("no exact format", pick(say.formats, say.formatsAuto), { format: null }),
];

const noTags: Tags = { title: "", artist: "", album: "", year: "", genre: "" };
const written = (Object.keys(say.tag) as (keyof Tags)[]).map((tag, i, all) => write(say.tag[tag], `my ${tag}`, { tags: { ...noTags, ...Object.fromEntries(all.slice(0, i + 1).map((one) => [one, `my ${one}`])) } }));

const sound: Steps = [
  tick("Spanish", { languages: ["en", "es"] }),
  tick("English, original", { languages: ["es"] }),
  tick("English, original", { languages: ["es", "en"] }),
  tick("Spanish", { languages: [] }),
  ...each("soundFormat", say.soundFormat, en.soundFormat.item),
  ...written,
  press(say.findTags, { tags: { title: "my title", artist: "Jan Morgenstern", album: "Sintel", year: "2010", genre: "soundtrack" } }),
  ...[true, false].flatMap((on) => [flip(say.squareCover, "squareCover", on), flip(say.even, "even", on), flip(say.noSilence, "noSilence", on)]),
  ...[0.5, 0.75, 1.25, 1.5, 2, 1].map((tempo) => step(`speed ${tempo}`, (page) => panel(page).getByRole("combobox", { name: say.tempo }).selectOption(`${tempo}`), { tempo })),
];

const allExtras = Object.keys(say.extraItem) as Extra[];
const spanish = { languages: ["es"] };

const text: Steps = [
  ...allExtras.map((extra, i) => tick(say.extraItem[extra], { extras: allExtras.slice(0, i + 1) })),
  tick(say.extraItem.description, { extras: allExtras.slice(1) }),
  step(
    "subtitles in Spanish, after looking for them",
    async (page) => {
      await panel(page).getByRole("textbox", { name: say.subtitlesSearch }).fill("span");
      await expect(panel(page).getByRole("checkbox", { name: "French" })).toHaveCount(0);
      await panel(page).getByRole("checkbox", { name: "Spanish" }).click();
    },
    { subtitles: { ...spanish, place: "inside" } },
  ),
  step("beside", pick(say.place, say.placeItem.beside), { subtitles: { ...spanish, place: "beside" } }),
  step("burned", pick(say.place, say.placeItem.burned), { subtitles: { ...spanish, place: "burned" } }),
  tick("Spanish", { subtitles: null }),
];

const chapter = { gatekeeper: { from: 0, to: 192 }, scales: { from: 192, to: 470 } };

const clip: Steps = [
  press(say.clipFirst, { clips: [{ from: 0, to: 30 }] }),
  write(say.clipTo, "1:15", { clips: [{ from: 0, to: 75 }] }),
  leave(say.clipFrom, "0:10", { clips: [{ from: 10, to: 75 }] }),
  press(say.clipAdd, { clips: [{ from: 10, to: 75 }, { from: 75, to: 105 }] }),
  flip(say.join, "join"),
  press(say.clipRemove, { clips: [{ from: 75, to: 105 }] }),
  flip(say.exact, "exact"),
  press(say.clipRemove, { clips: [] }),
  flip(say.split, "split"),
  tick("Scales", { split: false, clips: [chapter.scales] }),
  tick("The gatekeeper", { clips: [chapter.gatekeeper, chapter.scales] }),
  tick("Scales", { clips: [chapter.gatekeeper] }),
  tick("The gatekeeper", { clips: [] }),
  ...Object.entries(say.sponsorKind).flatMap(([kind, name]) => [
    step(`mark ${name}`, pick(name, say.sponsorDo.mark), { mark: [kind] }),
    step(`cut ${name}`, pick(name, say.sponsorDo.cut), { mark: [], cut: [kind] }),
    step(`keep ${name}`, pick(name, say.sponsorDo.keep), { cut: [] }),
  ]),
];

const { list: _, ...sorts } = say.sortItem;

const file: Steps = [
  write(say.name, "Sintel", { name: "Sintel" }),
  write(say.name, "Sintel - Open Movie by Blender Foundation", { name: null }),
  write(say.template, "{title}", { template: "{title}" }),
  step(
    "add a piece to the pattern",
    async (page) => {
      await panel(page).getByRole("button", { name: say.pieces.author, exact: true }).click();
      await expect(panel(page).getByRole("textbox", { name: say.template })).toBeFocused();
    },
    { template: "{title} - {author}" },
  ),
  write(say.template, "", { template: null }),
  flip(say.noEmoji, "noEmoji"),
  press(say.change, { folder: "/Users/me/Movies" }),
  ...each("sort", say.sort, sorts),
  ...each("date", say.date, say.dateItem),
  ...each("after", say.after, say.afterItem),
  press(en.settings.chooseFile, { script: "/Users/me/cookies.txt" }),
  press(en.settings.clear, { script: null }),
  flip(say.watched, "watched"),
  write(say.args, `--write-pages --referer "a b" --x='c'`, { args: ["--write-pages", "--referer", "a b", "--x=c"] }),
  write(say.args, "", { args: [] }),
  leave(say.args, "--no-mtime", { args: ["--no-mtime"] }),
];

const start = usual(bunny);

for (const [name, link, first, steps] of [
  ["the sentence of a video", sintel, start, sentence],
  ["the sentence of a live video", "https://www.youtube.com/live", start, live],
  ["the sentence of a list", playlist, { ...start, number: true, sort: "list" }, ofList],
  ["the strip of frames, with the keyboard", sintel, start, strip],
] as const)
  test(`${name} changes only what it says`, async ({ page }) => {
    await open(page, link);
    await walk<Choice>(page, "plan", 2, first, [...steps]);
  });

const tabs = { picture, sound, text, clip, file };

for (const [name, steps] of Object.entries(tabs))
  test(`the options of ${say.tabs[name as keyof typeof tabs]} change only what they say`, async ({ page }) => {
    test.slow();
    await open(page, sintel);
    await card(page).getByRole("button", { name: en.draft.options }).click();
    await pick(say.title, say.tabs[name as keyof typeof tabs])(page);
    await walk<Choice>(page, "plan", 2, start, steps);
  });

test("no choice of the core is left without a control", () => {
  // Private mode is in the menu of the field and applies to all the links. The core adds it to each choice.
  const elsewhere = ["private"];
  expect([...touched(sentence, live, ofList, strip, ...Object.values(tabs)), ...elsewhere].sort()).toEqual(Object.keys(start).sort());
});

test("the longest answers of the sentence open their options", async ({ page }) => {
  await open(page, sintel);
  for (const [now, answer, tab] of [
    [en.take.video, en.take.clipItem, say.tabs.clip],
    ["1080p60", en.quality.more, say.tabs.picture],
    [en.sound.original, en.sound.several, say.tabs.sound],
    [en.subtitles.none, en.subtitles.more, say.tabs.text],
    [en.chapters.one, en.chapters.some, say.tabs.clip],
  ]) {
    await turn(page, now, answer);
    await expect(panel(page).getByRole("group", { name: say.title }).getByRole("radio", { name: tab })).toBeChecked();
  }
  // The focus is on the word, outside the options. Escape closes the menu first and then the options.
  await card(page).getByRole("button", { name: en.chapters.one, exact: true }).click();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeHidden();
});

test("the handle of the strip follows the pointer", async ({ page }) => {
  await open(page, sintel);
  const handle = page.getByRole("slider", { name: en.draft.clipFrom });
  const all = (await handle.locator("xpath=../..").boundingBox())!;
  const box = (await handle.boundingBox())!;
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x + box.width / 2, y);
  await page.mouse.down();
  await page.mouse.move(all.x + all.width / 2, y, { steps: 5 });
  await page.mouse.up();
  // The sentence grows with the clip and moves the strip down.
  await expect(card(page).getByRole("button", { name: "7:24 to 14:48" })).toBeVisible();
  const now = (await handle.boundingBox())!;
  const middle = now.y + now.height / 2;
  // Moving the pointer over it without pressing doesn't change anything.
  await page.mouse.move(now.x + 2, middle);
  await page.mouse.move(now.x + 9, middle);
  await page.mouse.move(all.x + all.width / 4, middle, { steps: 5 });
  await expect(handle).toHaveAttribute("aria-valuenow", "444");
  await expect(card(page).getByRole("button", { name: "7:24 to 14:48" })).toBeVisible();
  // The strip shows the time under the pointer.
  const minute = handle.locator("xpath=../..").getByText(/^3:4\d$/);
  await expect(minute).toBeVisible();
  await page.mouse.move(0, 0);
  await expect(minute).toHaveCount(0);
});

test("a time that can't be says so and changes nothing", async ({ page }) => {
  await open(page, sintel);
  await turn(page, en.take.video, en.take.clipItem);
  await panel(page).getByRole("button", { name: say.clipFirst }).click();
  const to = panel(page).getByRole("textbox", { name: say.clipTo });
  for (const wrong of ["0:00", "20:00", "soon"]) {
    await to.fill(wrong);
    await expect(to).toHaveAttribute("aria-invalid", "true");
    await expect(to).toHaveAttribute("title", say.clipBad("14:48"));
    await to.press("Enter");
    await expect(to).toHaveValue("0:30");
  }
  expect(((await asked(page, "plan")).at(-1)![2] as Choice).clips).toEqual([{ from: 0, to: 30 }]);
});

test("a word of a video marks only the answer that is on", async ({ page }) => {
  test.slow();
  await open(page, sintel);
  const { take, sound, subtitles, chapters, soundFormat } = en;
  await marks(page, take.video, take.videoItem);
  await marks(page, "1080p60", "1080p60");
  await marks(page, sound.original, sound.originalItem("English"));
  await marks(page, subtitles.none, subtitles.noneItem);
  await marks(page, chapters.one, chapters.oneItem);
  await marks(page, "Downloads", "Downloads");

  await turn(page, take.video, take.bothItem);
  await marks(page, take.both, take.bothItem);
  await turn(page, "1080p60", "720p60");
  await marks(page, "720p60", "720p60");
  await turn(page, sound.original, "Spanish");
  await marks(page, "Spanish audio", "Spanish");
  await turn(page, subtitles.none, "English");
  await marks(page, "English subtitles", "English");
  await turn(page, chapters.one, chapters.splitItem(4));
  await marks(page, chapters.split(4), chapters.splitItem(4));

  // If you choose something that's only in the options, the menu selects the item that opens them.
  await card(page).getByRole("button", { name: en.draft.options }).click();
  await pick(say.title, say.tabs.sound)(page);
  await panel(page).getByRole("checkbox", { name: "English, original" }).click();
  await marks(page, sound.many(2), sound.several);
  await pick(say.title, say.tabs.text)(page);
  await panel(page).getByRole("checkbox", { name: "Spanish" }).click();
  await marks(page, subtitles.many(2), subtitles.more);
  await pick(say.title, say.tabs.picture)(page);
  await pick(say.formats, "720p60 H.264 MP4")(page);
  await marks(page, "720p60", "720p60", en.quality.more);

  await turn(page, take.both, take.soundItem);
  await marks(page, take.sound, take.soundItem);
  await marks(page, soundFormat.name.original, soundFormat.item.original);
  await turn(page, take.sound, take.extrasItem);
  await marks(page, take.extras, take.extrasItem);
  await turn(page, take.extras, take.videoItem);
  await page.getByRole("slider", { name: en.draft.clipTo }).press("ArrowLeft");
  await marks(page, take.clip("0:00", "14:47"), take.clipItem);
});

test("the subtitles say whether a machine wrote them, and the qualities what they weigh", async ({ page }) => {
  const line = (name: string) => page.locator("[popover]:popover-open").getByRole("menuitemradio").filter({ hasText: starting(name) }).first();
  for (const [link, text] of [[sintel, "English"], [bunny.url, `English${en.subtitles.automatic}`]] as const) {
    await open(page, link);
    await card(page).getByRole("button", { name: en.subtitles.none }).click();
    await expect(line("English")).toHaveText(text);
    await page.keyboard.press("Escape");
    await card(page).getByRole("button", { name: /^1080p/ }).click();
    await expect(line("1080p")).toHaveText(/^1080p\d* ?\d+(\.\d)? [MG]B$/);
  }
});

test("a word of a list, a channel or a live video marks only the answer that is on", async ({ page }) => {
  await open(page, playlist);
  await marks(page, en.take.many.video, en.take.manyItem.video);
  await marks(page, en.quality.bestOf, en.quality.best);
  await marks(page, en.number.on, en.number.onItem);
  await marks(page, en.folder.ofList("Downloads"), en.folder.ofListItem);
  await turn(page, en.folder.ofList("Downloads"), "Downloads");
  await marks(page, "Downloads", "Downloads");
  await turn(page, en.number.on, en.number.offItem);
  await marks(page, en.number.off, en.number.offItem);

  await open(page, "https://www.youtube.com/@BlenderOfficial");
  await marks(page, en.follow.off, en.follow.offItem);
  await turn(page, en.follow.off, en.follow.onItem);
  await marks(page, en.follow.on, en.follow.onItem);

  await open(page, "https://www.youtube.com/live");
  await marks(page, en.start.now, en.start.nowItem);
  await turn(page, en.start.now, en.start.firstItem);
  await marks(page, en.start.first, en.start.firstItem);
});

test("the name of a video changes on its card", async ({ page }) => {
  await open(page, sintel);
  const name = card(page).getByRole("textbox", { name: say.name });
  const title = "Sintel - Open Movie by Blender Foundation";
  const rename = (does: string, now: string, next: string, leave: "Enter" | "blur", gives: Partial<Choice>) =>
    step(does, async () => {
      await card(page).getByRole("button", { name: now, exact: true }).click();
      await name.fill(next);
      await (leave === "Enter" ? name.press("Enter") : name.blur());
    }, gives);
  await walk<Choice>(page, "plan", 2, start, [
    rename("a new name", title, "Dragons", "Enter", { name: "Dragons" }),
    rename("another, and click elsewhere", "Dragons", "Snow", "blur", { name: "Snow" }),
    rename("the one it had", "Snow", title, "Enter", { name: null }),
  ]);
});

test("the options close with their button, and say when there is nothing to choose", async ({ page }) => {
  await open(page, "https://soundcloud.com/a-song");
  await card(page).getByRole("button", { name: en.draft.options }).click();
  await pick(say.title, say.tabs.text)(page);
  await expect(panel(page)).toContainText(say.subtitlesNone);
  await panel(page).getByRole("button", { name: say.close }).click();
  await expect(panel(page)).toHaveCount(0);
});

test("following a channel can wait", async ({ page }) => {
  await open(page, "https://www.youtube.com/@BlenderOfficial");
  await turn(page, en.follow.off, en.follow.onItem);
  await turn(page, en.follow.on, en.follow.offItem);
  await download(page).click();
  await expect.poll(async () => (await asked(page, "startList")).length).toBe(1);
  expect(await asked(page, "follow")).toEqual([]);
});

test("the videos that come with a new channel know which one it is", async ({ page }) => {
  await open(page, "https://www.youtube.com/@BlenderOfficial");
  await turn(page, en.follow.off, en.follow.onItem);
  await download(page).click();
  await expect.poll(async () => (await asked(page, "startList")).length).toBe(1);
  const [{ id }] = await page.evaluate(() => window.pretend.follows.get());
  expect((await asked(page, "startList"))[0].at(-1)).toEqual({ follow: id });
});

test("the last language can't be taken off", async ({ page }) => {
  await open(page, sintel);
  await turn(page, en.sound.original, en.sound.several);
  await expect(panel(page).getByRole("checkbox", { name: "English, original" })).toBeDisabled();
  await panel(page).getByRole("checkbox", { name: "French" }).click();
  await expect(panel(page).getByRole("checkbox", { name: "English, original" })).toBeEnabled();
});

test("the page and the command of a link", async ({ page }) => {
  await ownClipboard(page);
  await open(page, sintel);
  await card(page).getByRole("button", { name: en.draft.options }).click();
  await pick(say.title, say.tabs.file)(page);
  await asks(page, () => panel(page).getByRole("button", { name: say.source }).click(), ["openLink", sintel]);
  await panel(page).getByRole("button", { name: say.copyCommand }).click();
  await expect(panel(page).getByRole("button", { name: say.copied }).locator("svg")).toHaveClass(/lucide-check/);
  // It has to work in a terminal, so arguments with spaces or symbols have quotes.
  expect(await copied(page)).toBe(`yt-dlp -f 299+140 -o 'Sintel - Open Movie by Blender Foundation.%(ext)s' -- '${sintel}'`);
  await expect(panel(page).getByRole("button", { name: say.copyCommand })).toBeVisible();
});

test("the menu of the button says when it starts", async ({ page }) => {
  await open(page, sintel);
  const { now, inOneHour, paused } = en.draft;
  for (const [answer, origin] of [[now, {}], [inOneHour, { startAt: expect.any(Number) }], [paused, { paused: true }]] as const) {
    await card(page).getByRole("button", { name: en.draft.later }).click();
    await page.getByRole("menuitem", { name: answer, exact: true }).click();
    await expect.poll(async () => (await asked(page, "start")).at(-1)?.[3]).toEqual(origin);
    await paste(page, sintel);
    await download(page).waitFor();
  }
  const hour = ((await asked(page, "start"))[1][3] as { startAt: number }).startAt - Date.now() / 1000;
  expect(hour).toBeGreaterThan(3500);
  expect(hour).toBeLessThanOrEqual(3600);
});

test("which videos of a list", async ({ page }) => {
  await page.goto("/?still");
  await page.locator("nav").waitFor();
  const places = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);
  // You already have the second of the 16, and the 14th isn't public.
  const news = places(1, 16).filter((place) => place !== 2 && place !== 14);
  for (const [answer, expected] of [
    [null, news],
    [en.which.allItem, places(1, 16).filter((place) => place !== 14)],
    [en.which.newItem, news],
    [en.which.firstItem(10), places(1, 10)],
  ] as const) {
    await paste(page, playlist);
    await download(page).waitFor();
    if (answer) await turn(page, en.which.some(14, 16), answer);
    await download(page).click();
    await expect(card(page)).toHaveCount(0);
    const [, title, site, count, picked] = (await asked(page, "startList")).at(-1)! as [string, string, string, number, { place: number }[]];
    expect([title, site, count]).toEqual(["Open movies", "YouTube", 16]);
    expect(picked.map(({ place }) => place)).toEqual(expected);
  }

  await paste(page, playlist);
  await download(page).waitFor();
  await turn(page, en.which.some(14, 16), en.which.noneItem);
  await expect(download(page)).toBeDisabled();
  await turn(page, en.which.none, en.which.newItem);
  await turn(page, en.which.some(14, 16), en.which.noneItem);
  await turn(page, en.which.none, en.which.chooseItem);
  await expect(card(page).getByRole("checkbox", { name: "Sintel" })).toBeVisible();
  await turn(page, en.which.none, en.which.reversed);
  await page.keyboard.press("Escape");
  await expect(card(page).getByRole("listitem").first()).toContainText("Elephants Dream");
  await card(page).getByRole("checkbox", { name: "Elephants Dream" }).click();
  await download(page).click();
  await expect.poll(async () => ((await asked(page, "startList")).at(-1)![4] as { place: number; entry: { title: string } }[]).map(({ place, entry }) => [place, entry.title])).toEqual([[1, "Elephants Dream"]]);
});

test("one video of a list can be different", async ({ page }) => {
  await open(page, playlist);
  await card(page).getByRole("button", { name: en.list.show }).click();
  for (const [title, answer] of [["Sintel", "2160p"], ["Sintel", "Audio"], ["Sintel", en.list.same], ["Spring", "Audio"], ["Hero", "480p"]]) {
    await card(page).getByRole("button", { name: en.list.own(title) }).click();
    await page.getByRole("menu", { name: en.list.own(title) }).getByRole("menuitemradio", { name: answer }).click();
  }
  await download(page).click();
  await expect.poll(async () => (await asked(page, "startList")).length).toBe(1);
  const picked = (await asked(page, "startList"))[0][4] as { entry: { title: string }; own: object }[];
  const own = Object.fromEntries(picked.map((one) => [one.entry.title, one.own]));
  expect([own.Sintel, own.Spring, own.Hero, own.Charge]).toEqual([{}, { take: "sound" }, { take: "video", height: 480 }, undefined]);
});

test("the links of a list go to a file", async ({ page }) => {
  await open(page, playlist);
  await card(page).getByRole("button", { name: en.list.show }).click();
  await turn(page, en.which.some(14, 16), en.which.noneItem);
  await card(page).getByRole("checkbox", { name: "Hero" }).click();
  await asks(page, () => card(page).getByRole("button", { name: en.list.save }).click(), ["saveText", "Open movies.txt", "https://www.youtube.com/watch?v=film-8\n"]);
});

test("a long channel can bring the rest of its videos", async ({ page }) => {
  const channel = "https://www.youtube.com/@BlenderOfficial";
  await open(page, channel);
  await card(page).getByRole("button", { name: en.list.show }).click();
  await asks(page, () => card(page).getByRole("button", { name: en.list.readAll }).click(), ["read", channel, true]);
});

test("a video of a list can bring the whole list", async ({ page }) => {
  await open(page, `${sintel}&list=open`);
  await asks(page, () => card(page).getByRole("button", { name: en.draft.getList }).click(), ["read", playlist, false]);
  await expect(card(page).getByRole("button", { name: en.which.some(14, 16) })).toBeVisible();
});
