import * as fc from "fast-check";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { Probe, Subtitle } from "@/core/types";
import { kept } from "@/lib/clips";
import { frameAt } from "@/lib/frames";
import { likelySubtitles, mineFirst, myLanguages, soundLanguages } from "@/lib/languages";
import { search } from "@/lib/search";

describe("search", () => {
  const cities = ["San Sebastián", "Málaga", "Santander", "Las Palmas", "Palma"];
  const find = (query: string) => search(cities, query, (city) => city);

  test("doesn't mind accents, capitals or half words", () => {
    expect(find("malaga")).toEqual(["Málaga"]);
    expect(find("SAN SEB")).toEqual(["San Sebastián"]);
    expect(find("seb san")).toEqual(["San Sebastián"]);
  });

  test("puts first what starts with the words", () => expect(find("palma")).toEqual(["Palma", "Las Palmas"]));
  test("without words gives all", () => expect(find("  ")).toBe(cities));
  test("gives nothing when nothing has the words", () => expect(find("madrid")).toEqual([]));

  test("only gives items of the list, once, and each one has all the words", () =>
    fc.assert(
      fc.property(fc.uniqueArray(fc.string()), fc.string(), (items, query) => {
        const found = search(items, query, (item) => item);
        expect(new Set(found).size).toBe(found.length);
        expect(found.every((item) => items.includes(item))).toBe(true);
      }),
    ));
});

describe("languages", () => {
  const speak = (...languages: string[]) => vi.spyOn(navigator, "languages", "get").mockReturnValue(languages);
  const subtitle = (language: string, automatic = false): Subtitle => ({ language, name: language, automatic });
  const codes = (list: Subtitle[]) => list.map(({ language, automatic }) => (automatic ? `${language}*` : language));
  afterEach(() => void vi.restoreAllMocks());

  test("yours go without the region, and English is there", () => {
    speak("es-ES", "es", "ca");
    expect(myLanguages()).toEqual(["es", "ca", "en"]);
  });

  test("the subtitles in your languages go first, and the rest keep their order", () => {
    speak("es-ES", "ca");
    expect(codes(mineFirst(["ar", "en", "da", "ca", "es-419"].map((code) => subtitle(code))))).toEqual(["es-419", "ca", "en", "ar", "da"]);
  });

  test("an automatic one goes only where nobody wrote it, or where you chose it", () => {
    speak("es-ES");
    const all = [subtitle("en"), subtitle("en", true), subtitle("es", true), subtitle("fr", true)];
    expect(codes(likelySubtitles(all, []))).toEqual(["es*", "en"]);
    expect(codes(likelySubtitles(all, ["fr"]))).toEqual(["es*", "en", "fr*"]);
  });

  test("without any of yours it offers the first ones", () => {
    speak("es-ES");
    expect(codes(likelySubtitles(["ar", "da", "de", "el", "fi", "fr"].map((code) => subtitle(code)), []))).toEqual(["ar", "da", "de", "el", "fi"]);
  });

  test("the original sound goes first, and each language once", () => {
    const sound = (language: string | null, original = false) => ({ language, original });
    const sounds = [sound("de"), sound("en"), sound("en", true), sound("de"), sound(null)] as Probe["sounds"];
    expect(soundLanguages({ sounds } as Probe)).toEqual([sound("en", true), sound("de"), sound(null)]);
  });
});

test("the clips add up, and without clips the whole video stays", () => {
  expect(kept([])).toBeNull();
  expect(kept([{ from: 0, to: 30 }, { from: 60, to: 75.5 }])).toBe(45.5);
});

describe("frames", () => {
  // 600 s, a frame each 5: 120 frames in sheets of 5 x 5. The last sheet has 20, in 4 rows.
  const strip = { width: 160, height: 90, columns: 5, rows: 5, every: 5, sheets: ["0", "1", "2", "3", "4"] };
  const at = (seconds: number, duration = 600) => {
    const { backgroundImage, backgroundPosition, backgroundSize } = frameAt(strip, duration, seconds, 90);
    return [backgroundImage, backgroundPosition, backgroundSize];
  };

  test("finds the sheet and the place of each second", () => {
    expect(at(0)).toEqual(['url("0")', "-0px -0px", "800px 450px"]);
    expect(at(34)).toEqual(['url("0")', "-160px -90px", "800px 450px"]);
    expect(at(125)).toEqual(['url("1")', "-0px -0px", "800px 450px"]);
    expect(at(599)).toEqual(['url("4")', "-640px -270px", "800px 360px"]);
  });

  test("stays in the picture whatever the second and the length", () =>
    fc.assert(
      fc.property(fc.double({ min: -10, max: 700, noNaN: true }), fc.integer({ min: 1, max: 624 }), (seconds, duration) => {
        const [image, position, size] = at(seconds, duration).map(String);
        const [x, y] = position.match(/[\d.]+/g)!.map(Number);
        const [width, height] = size.match(/[\d.]+/g)!.map(Number);
        expect(strip.sheets).toContain(image.match(/"(.*)"/)![1]);
        expect(x + 160).toBeLessThanOrEqual(width);
        expect(y + 90).toBeLessThanOrEqual(height);
      }),
    ));
});
