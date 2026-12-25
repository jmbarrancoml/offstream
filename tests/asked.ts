import { expect, type Page } from "@playwright/test";
import type {} from "../dev/fixture";

// The pretend core writes down what the window asks for. A test presses one thing and compares: a button that
// does nothing, or that changes something else, makes it fail.

type Call = Window["asked"][number];

/** What the window has asked for, all of it or only the calls with a name. */
export const asked = (page: Page, name?: string) => page.evaluate((only) => window.asked.filter(([one]) => !only || one === only), name);

/** Presses something and waits for a call. */
export async function asks(page: Page, act: () => Promise<unknown>, ...calls: Call[]) {
  const { length } = await asked(page);
  await act();
  for (const call of calls) await expect.poll(async () => (await asked(page)).slice(length), call[0]).toContainEqual(call);
}

/** Something to press, and the only thing that has to change with it. */
export type Step<T> = { does: string; act: (page: Page) => Promise<unknown>; gives: Partial<T> };

const different = <T extends object>(before: T, after: T) =>
  Object.fromEntries(Object.entries(after).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key as keyof T])));

/** Takes the steps one after another. `call` is what the window asks for with each change, with the new value in the place `at`. */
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

/** The names of all that some steps change. */
export const touched = <T>(...steps: Step<T>[][]) => [...new Set(steps.flat().flatMap(({ gives }) => Object.keys(gives)))].sort();

/** Gives the page a clipboard of its own, so the tests leave the one of the computer alone. */
export const ownClipboard = (page: Page, text = "") =>
  page.addInitScript((start) => {
    let kept = start;
    Object.defineProperty(navigator, "clipboard", { value: { readText: async () => kept, writeText: async (next: string) => void (kept = next) } });
  }, text);

export const copied = (page: Page) => page.evaluate(() => navigator.clipboard.readText());
