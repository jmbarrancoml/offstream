import { expect, type Page } from "@playwright/test";
import type {} from "../dev/fixture";

// The fake core keeps a list of the calls that the window makes. A test clicks something and checks that list, so it fails if
// a button does nothing or changes something else.

type Call = Window["asked"][number];

/** The calls that the window has made, all of them or only the ones with this name. */
export const asked = (page: Page, name?: string) => page.evaluate((only) => window.asked.filter(([one]) => !only || one === only), name);

/** Does something and waits for the calls that it should make. */
export async function asks(page: Page, act: () => Promise<unknown>, ...calls: Call[]) {
  const { length } = await asked(page);
  await act();
  for (const call of calls) await expect.poll(async () => (await asked(page)).slice(length), call[0]).toContainEqual(call);
}

/** An action, and the only fields that it should change. */
export type Step<T> = { does: string; act: (page: Page) => Promise<unknown>; gives: Partial<T> };

const different = <T extends object>(before: T, after: T) =>
  Object.fromEntries(Object.entries(after).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key as keyof T])));

/** Runs the steps in order. The window makes the call `call` after each change, with the new value in its argument `at`. */
export async function walk<T extends object>(page: Page, call: string, at: number, first: T, steps: Step<T>[]) {
  let before = first;
  for (const { does, act, gives } of steps) {
    const { length } = await asked(page, call);
    await act(page);
    await expect.poll(async () => (await asked(page, call)).length, `${does} changes something`).toBeGreaterThan(length);
    const after = (await asked(page, call)).at(-1)![at] as T;
    expect(different(before, after), does).toEqual(gives);
    before = after;
  }
}

/** The names of the fields that some steps change. */
export const touched = <T>(...steps: Step<T>[][]) => [...new Set(steps.flat().flatMap(({ gives }) => Object.keys(gives)))].sort();

/** Gives the page a fake clipboard, so the tests don't use the computer's. */
export const ownClipboard = (page: Page, text = "") =>
  page.addInitScript((start) => {
    let kept = start;
    Object.defineProperty(navigator, "clipboard", { value: { readText: async () => kept, writeText: async (next: string) => void (kept = next) } });
  }, text);

export const copied = (page: Page) => page.evaluate(() => navigator.clipboard.readText());
