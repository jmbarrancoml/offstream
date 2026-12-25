import { t } from "@/text/text";

const units = ["bytes", "KB", "MB", "GB", "TB"];

/** 304_900_000 gives "305 MB". It counts in thousands, like Finder. */
export function bytes(value: number): string {
  let unit = 0;
  while (value >= 999.5 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${value >= 9.95 || unit < 2 ? Math.round(value) : value.toFixed(1)} ${units[unit]}`;
}

/** 75 gives "1:15" and 3675 gives "1:01:15". With `tenths`, 75.4 gives "1:15.4". */
export function clock(seconds: number, tenths = false): string {
  const whole = tenths ? Math.floor(seconds * 10 + 1e-6) / 10 : Math.round(seconds);
  const h = Math.floor(whole / 3600);
  const m = Math.floor((whole % 3600) / 60);
  const s = Math.floor(whole % 60);
  const rest = tenths && whole % 1 ? `.${Math.round((whole % 1) * 10)}` : "";
  return `${h ? `${h}:${String(m).padStart(2, "0")}` : m}:${String(s).padStart(2, "0")}${rest}`;
}

/** Reads what people type: "1:15", "1:01:15.5", "75", "1m15s". Gives null when it isn't a time. */
export function parseClock(text: string): number | null {
  const clean = text.trim().toLowerCase().replace(",", ".");
  const words = clean.match(/^(?:(\d+)h)?\s*(?:(\d+)m)?\s*(?:(\d+(?:\.\d+)?)s)?$/);
  if (clean && words?.slice(1).some(Boolean)) return Number(words[1] ?? 0) * 3600 + Number(words[2] ?? 0) * 60 + Number(words[3] ?? 0);
  if (!/^\d+(:\d{1,2}){0,2}(\.\d+)?$/.test(clean)) return null;
  return clean.split(":").reduce((total, part) => total * 60 + Number(part), 0);
}

/** 74 gives "1 min 14 s". */
export function wait(seconds: number): string {
  // It rounds first, or 119.7 would be "1 min 60 s".
  const whole = Math.max(1, Math.round(seconds));
  if (whole < 60) return `${whole} s`;
  if (whole < 600) return `${Math.floor(whole / 60)} min ${whole % 60} s`;
  const minutes = Math.round(whole / 60);
  return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

/** A day like "24 Dec 2026", in the language of the app. */
export const day = (seconds: number) => new Intl.DateTimeFormat(t.locale, { day: "numeric", month: "short", year: "numeric" }).format(seconds * 1000);

/** A moment close to now, in seconds since 1970: "tomorrow, 2:00", "today, 18:30" or "24 Dec 2026". */
export function moment(seconds: number): string {
  const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(seconds * 1000) - midnight(Date.now())) / 86_400_000);
  if (Math.abs(days) > 1) return day(seconds);
  const time = new Intl.DateTimeFormat(t.locale, { hour: "numeric", minute: "2-digit", hourCycle: "h23" }).format(seconds * 1000);
  return `${new Intl.RelativeTimeFormat(t.locale, { numeric: "auto" }).format(days, "day")}, ${time}`;
}

/** An address without the part that is the same in all of them. */
export const address = (url: string) => url.replace(/^https?:\/\/(www\.)?/, "");

/** The last part of a path, for people. */
export function folderName(path: string): string {
  return path.replace(/\/+$/, "").split("/").pop() || path;
}
