import type { Settings } from "@/core/types";
import { en, type Text } from "@/text/en";
import { es } from "@/text/es";

const languages = { en, es };
type Language = keyof typeof languages;

const KEY = "language";

/** The language to use: the one you chose, or the first of the system that the app speaks. */
function current(): Language {
  const chosen = localStorage.getItem(KEY);
  if (chosen && chosen in languages) return chosen as Language;
  return (navigator.languages.map((code) => code.split("-")[0]).find((code) => code in languages) as Language | undefined) ?? "en";
}

export const language = current();
export const t: Text = languages[language];
document.documentElement.lang = language;

/** Keeps the language of the settings for the next start, and starts again when it isn't the one on screen. */
export function chooseLanguage(chosen: Settings["language"]) {
  if ((localStorage.getItem(KEY) ?? "system") === chosen) return;
  localStorage.setItem(KEY, chosen);
  if (current() !== language) location.reload();
}

const names = new Intl.DisplayNames([language], { type: "language", languageDisplay: "standard" });

/** "es-419" gives "Spanish (Latin America)". Gives the code when nobody has a name for it. */
export function languageName(code: string | null): string {
  if (!code) return t.unknown;
  try {
    const [base, region] = code.split("-");
    const name = names.of(region && region.length > 4 ? base : code) ?? code;
    return t.languageCase(name);
  } catch {
    return code;
  }
}
