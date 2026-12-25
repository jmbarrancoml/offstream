import { describe, expect, test } from "vitest";
import { en } from "@/text/en";
import { es } from "@/text/es";

type Leaf = { path: string; value: unknown };

const leaves = (value: unknown, path = ""): Leaf[] =>
  value && typeof value === "object" && !Array.isArray(value) ? Object.entries(value).flatMap(([key, one]) => leaves(one, path ? `${path}.${key}` : key)) : [{ path, value }];

const all = { en: leaves(en), es: leaves(es) };

/** Turns an entry into text. Some are functions that need a number, a name or a list. */
function said({ path, value }: Leaf): string[] {
  if (typeof value === "string") return [value];
  if (typeof value !== "function") return [];
  // The sentences need parts of the interface, so the screen tests check them.
  if (path === "sentence" || path === "following.sentence") return [];
  const say = (part: unknown) => String((value as (...parts: unknown[]) => unknown)(part, part, part));
  try {
    return [1, 2, 1234].map(say);
  } catch {
    // It takes a name.
    return [say("name")];
  }
}

test("Spanish has the same texts as English, with the same gaps", () => {
  const shape = (list: Leaf[]) => list.map(({ path, value }) => `${path} ${typeof value === "function" ? `(${value.length})` : typeof value}`).sort();
  expect(shape(all.es)).toEqual(shape(all.en));
});

describe.each(["en", "es"] as const)("%s", (language) => {
  test.each(all[language].filter((leaf) => said(leaf).length))("$path is well written", (leaf) => {
    for (const text of said(leaf)) {
      expect(text.trim(), "it has words").not.toBe("");
      expect(text, "no gap is left empty").not.toMatch(/undefined|NaN|\[object|\$\{/);
      expect(text, "the marks of a good text").not.toMatch(/\.\.\.|—|–| {2}|\w'\w|"/);
      expect(text, "no emojis").not.toMatch(/\p{Extended_Pictographic}/u);
    }
  });

  test("a single thing isn't written as several", () => {
    const wrong = language === "en" ? /\b1 (videos|links|files|photos|chapters|clips|hours|days|minutes)\b/ : /\b1 (vídeos|enlaces|archivos|fotos|capítulos|recortes|horas|días|minutos)\b/;
    // The app has another text for one clip, one chapter or one day.
    const neverOne = ["take.clips", "chapters.split", "following.keep.days", "following.keep.daysItem"];
    const bad = all[language].flatMap((leaf) => {
      const text = typeof leaf.value === "function" && !neverOne.includes(leaf.path) ? said(leaf)[0] : undefined;
      return text && wrong.test(text) ? [`${leaf.path}: ${text}`] : [];
    });
    expect(bad).toEqual([]);
  });
});

test("the app uses each text", () => {
  const files = import.meta.glob<string>(["/src/**/*.{ts,tsx}", "!/src/text/{en,es}.ts"], { query: "?raw", import: "default", eager: true });
  const code = Object.values(files).join("\n");
  // The app can use a text by its name, or use its whole group, like the error titles.
  const used = (path: string) => {
    const parts = path.split(".");
    return new RegExp(`\\b${parts.at(-1)}\\b`).test(code) || parts.slice(0, -1).some((group) => new RegExp(`\\.${group}\\b(?!\\.)`).test(code));
  };
  expect(all.en.map(({ path }) => path).filter((path) => !used(path))).toEqual([]);
});

test("nothing is left in English in the Spanish texts", () => {
  // Names, codes and words that are the same in both languages.
  const english = new Map(all.en.map(({ path, value }) => [path, value]));
  const same = all.es.filter(({ path, value }) => typeof value === "string" && value === english.get(path) && /[a-z]{4}/i.test(value)).map(({ path, value }) => `${path}: ${value}`);
  expect(same).toMatchInlineSnapshot(`
    [
      "list.short: Short",
      "take.many.sound: audio",
      "take.manyItem.sound: Audio",
      "soundFormat.name.opus: Opus",
      "soundFormat.name.flac: FLAC",
      "soundFormat.item.original: Original",
      "soundFormat.item.opus: Opus",
      "soundFormat.item.flac: FLAC",
      "details.tabs.sound: Audio",
      "details.containerItem.auto: Auto",
      "details.containerItem.webm: WebM",
      "details.shapeItem.vertical: Vertical",
      "details.sponsor: SponsorBlock",
      "jobs.step.sound: Audio",
      "library.sound: Audio",
      "following.skip.shorts: Shorts",
      "settings.recipeSitesHint: youtube.com, youtube.com/@Blender",
      "settings.proxy: Proxy",
      "settings.proxyHint: socks5://127.0.0.1:1080",
      "settings.noticeKind.telegram: Telegram",
      "settings.noticeKind.discord: Discord",
      "settings.noticeKind.ntfy: ntfy",
      "settings.noticeKind.webhook: Webhook",
      "settings.noticeTo.webhook: https://…",
      "settings.textItem.normal: Normal",
      "settings.languageItem.en: English",
      "settings.languageItem.es: Español",
    ]
  `);
});
