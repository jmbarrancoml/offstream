import type { Probe, Subtitle } from "@/core/types";

const base = (code: string) => code.split("-")[0];

/** Your languages and English, without regions. */
export const myLanguages = () => [...new Set([...navigator.languages.map(base), "en"])];

/** Your languages first, then English. The rest give Infinity. */
function rank(code: string): number {
  const at = myLanguages().indexOf(base(code));
  return at < 0 ? Infinity : at;
}

/** The languages of the sound, with the original first. */
export function soundLanguages({ sounds }: Probe) {
  const seen = new Map<string | null, { language: string | null; original: boolean }>();
  for (const { language, original } of sounds) seen.set(language, { language, original: original || !!seen.get(language)?.original });
  return [...seen.values()].sort((a, b) => Number(b.original) - Number(a.original));
}

/** Puts the subtitles in your languages before the others. */
export function mineFirst(subtitles: Subtitle[]): Subtitle[] {
  return subtitles.toSorted((a, b) => Math.min(rank(a.language), 99) - Math.min(rank(b.language), 99));
}

/** The few subtitles to offer first: the ones in your languages and those you already chose. */
export function likelySubtitles(subtitles: Subtitle[], chosen: string[]): Subtitle[] {
  const good = subtitles.filter(({ language }) => rank(language) < Infinity || chosen.includes(language));
  const written = good.filter((one) => !one.automatic);
  // An automatic one is no use when a person wrote the same language.
  const automatic = good.filter((one) => one.automatic && (chosen.includes(one.language) || !written.some(({ language }) => base(language) === base(one.language))));
  const list = mineFirst([...written, ...automatic]);
  return (list.length ? list : subtitles).slice(0, 5);
}
