import type { Settings } from "@/core/types";
import { en, type Text } from "@/text/en";
import { es } from "@/text/es";

const languages = { en, es };
type Language = keyof typeof languages;

const KEY = "language";

/** The language you chose, or the first of your system's languages that the app has. */
function current(): Language {
  const chosen = localStorage.getItem(KEY);
  if (chosen && chosen in languages) return chosen as Language;
  return (navigator.languages.map((code) => code.split("-")[0]).find((code) => code in languages) as Language | undefined) ?? "en";
}

export const language = current();
export const t: Text = languages[language];
document.documentElement.lang = language;

/** Saves the language from the settings. If it isn't the one on screen, it reloads the page. */
export function chooseLanguage(chosen: Settings["language"]) {
  if ((localStorage.getItem(KEY) ?? "system") === chosen) return;
  localStorage.setItem(KEY, chosen);
  if (current() !== language) location.reload();
}

const names = new Intl.DisplayNames([language], { type: "language", languageDisplay: "standard" });

/** "es-419" returns "Spanish (Latin America)". If the code has no name, it returns the code. */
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
