import { useSyncExternalStore } from "react";
import { core, type Screen } from "@/core/core";
import type { Choice, Engine, Follow, Found, Item, Job, List, Origin, Picked, Plan, Probe, Ready, Recipe, Settings, Trouble } from "@/core/types";
import { address } from "@/lib/format";
import { chooseLanguage } from "@/text/text";

export type { Screen };

/** What you decided about one video of a list. */
export type Mark = { on: boolean; own: Partial<Choice> };

/** A link that you pasted and haven't started yet. */
export type Draft = {
  id: string;
  url: string;
  /** The words to search for, if you typed those instead of a link. */
  words: string | null;
  probe: Probe | null;
  choice: Choice | null;
  plan: Plan | null;
  trouble: Trouble | null;
  /** You pressed Enter before the app finished reading the link. */
  armed: boolean;

  list: List | null;
  /** One for each video of the list. */
  marks: Mark[];
  /** The last video of the list goes first. */
  reversed: boolean;
  /** Follow this channel or list, to download its new videos. */
  follow: boolean;
  /** The file, when you already have this video. */
  had: string | null;
  /** The list that this video belongs to. */
  whole: string | null;
};

export type Tab = "picture" | "sound" | "text" | "clip" | "file";

export type State = {
  screen: Screen;
  drafts: Draft[];
  jobs: Job[];
  library: Item[];
  follows: Follow[];
  settings: Settings | null;
  engine: Engine | null;
  /** The draft whose options are open on the right. */
  open: { id: string; tab: Tab } | null;
  /** The section of Settings to show. */
  section: string | null;
  /** The item of the library that is playing. */
  playing: string | null;
  private: boolean;
  /** The computer sleeps when the queue ends. */
  sleepy: boolean;
};

let state: State = {
  screen: "downloads",
  drafts: [],
  jobs: [],
  library: [],
  follows: [],
  settings: null,
  engine: null,
  open: null,
  section: null,
  playing: null,
  private: false,
  sleepy: false,
};
const listeners = new Set<() => void>();

function set(patch: Partial<State>) {
  state = { ...state, ...patch };
  listeners.forEach((listen) => listen());
}

export function useApp<T>(pick: (state: State) => T): T {
  return useSyncExternalStore(
    (listen) => {
      listeners.add(listen);
      return () => listeners.delete(listen);
    },
    () => pick(state),
  );
}

/** Connects the window to the core. Returns a function that disconnects it. */
export function connect(): () => void {
  const stops = [
    core.onJobs((jobs) => set({ jobs })),
    core.onLibrary((library) => set({ library })),
    core.onFollows((follows) => set({ follows })),
    core.onSettings((settings) => {
      chooseLanguage(settings.language);
      set({ settings });
    }),
    core.onEngine((engine) => set({ engine })),
    core.onGo(go),
    core.onAdded((links) => links.forEach(addLinks)),
  ];
  return () => stops.forEach((stop) => stop());
}

export const go = (screen: Screen, section: string | null = null) => set({ screen, section });
export const openOptions = (id: string, tab: Tab) => set({ screen: "downloads", open: { id, tab } });
export const closeOptions = () => set({ open: null });
export const play = (playing: string | null) => set({ playing });

export async function goPrivate(on: boolean) {
  set({ private: on });
  await core.goPrivate(on);
}

export async function sleepAtTheEnd(on: boolean) {
  set({ sleepy: on });
  await core.sleepAtTheEnd(on);
}

export async function saveSettings(patch: Partial<Settings>) {
  if (!state.settings) return;
  const settings = { ...state.settings, ...patch };
  set({ settings });
  await core.save(settings);
}

/** Finds the links in a pasted text. They can come without "https://", like "youtu.be/abc". */
export function linksIn(text: string): string[] {
  const found = text.match(/(?:https?:\/\/|\b(?:[a-z0-9-]+\.)+[a-z]{2,}\/)[^\s"'<>]+/gi) ?? [];
  // Punctuation after a link belongs to the sentence. A closing bracket stays if the link has an opening one.
  const clean = found.map((link) => link.replace(link.includes("(") ? /[.,;:!?]+$/ : /[.,;:!?)\]]+$/, ""));
  return [...new Set(clean.map((link) => (/^https?:/i.test(link) ? link : `https://${link}`)))];
}

/** With this many links or more, the app shows one card for all of them. */
const MANY = 4;

/** Browsers only have `randomUUID` on https pages, and a phone opens this one over http. */
const newId = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (byte) => byte.toString(16).padStart(2, "0")).join("");

const blank = (url: string, words: string | null = null): Draft => ({
  id: newId(),
  url,
  words,
  probe: null,
  choice: null,
  plan: null,
  trouble: null,
  armed: false,
  list: null,
  marks: [],
  reversed: false,
  follow: false,
  had: null,
  whole: null,
});

const add = (drafts: Draft[]) => set({ screen: "downloads", drafts: [...drafts, ...state.drafts] });

/** Adds the links in a text and returns how many it found. */
export function addLinks(text: string): number {
  const links = linksIn(text);
  if (links.length >= MANY) {
    void core.readText(text).then((ready) => ready && addReady(ready));
    return links.length;
  }
  const fresh = links.filter((url) => !state.drafts.some((draft) => draft.url === url)).map((url) => blank(url));
  if (fresh.length) add(fresh);
  fresh.forEach(({ id }) => void read(id));
  return links.length;
}

/** Replaces a page that yt-dlp couldn't read with a video that the app found in it. */
export async function takeFound(id: string, found: Found) {
  await core.cameFrom(found);
  void core.closeFinder();
  removeDraft(id);
  addLinks(found.url);
}

/** Adds a card for something the app has already read, like a file with links. */
export function addReady(ready: Ready) {
  const draft = blank(ready.probe.url);
  add([{ ...draft, ...readyParts(ready) }]);
}

/** Searches for videos. */
export function look(words: string) {
  const draft = blank(words, words);
  add([draft]);
  void read(draft.id);
}

const draftOf = (id: string) => state.drafts.find((draft) => draft.id === id);

function change(id: string, patch: Partial<Draft>) {
  set({ drafts: state.drafts.map((draft) => (draft.id === id ? { ...draft, ...patch } : draft)) });
}

function readyParts({ probe, choice, plan, list, had, whole }: Ready): Partial<Draft> {
  // Search results start unselected. In a list, the videos you don't have start selected.
  const marks = (list?.entries ?? []).map((entry): Mark => ({ on: list!.kind !== "search" && !entry.had && !entry.closed, own: {} }));
  return { probe, choice, plan, list, had, whole, marks };
}

/** Reads a link again, or for the first time. */
export async function read(id: string, all = false) {
  const draft = draftOf(id);
  if (!draft) return;
  change(id, { trouble: null, ...(all ? { probe: null } : {}) });
  try {
    const ready = draft.words ? await core.search(draft.words) : await core.read(draft.url, all);
    change(id, readyParts(ready));
    // Quick mode doesn't start a list or a video you already have, because you have to decide first.
    const quick = state.settings?.quick && !ready.list && !ready.had;
    if (draftOf(id)?.armed || quick) download(id);
  } catch (trouble) {
    change(id, { trouble: trouble as Trouble, armed: false });
  }
}

/** Queues a video that isn't out yet. */
export async function waitFor(url: string) {
  const site = new URL(url).hostname.replace(/^www\./, "");
  const probe: Probe = { url, item: null, id: "", site, title: address(url), author: null, home: null, duration: null, thumbnail: null, published: null, live: "upcoming", pictures: [], sounds: [], subtitles: [], chapters: [], strip: null, photos: null, from: null };
  await core.start(probe, await core.withRecipe(probe, null));
}

/** Replaces a video with the list it belongs to. */
export function takeWhole(id: string) {
  const whole = draftOf(id)?.whole;
  if (!whole) return;
  change(id, { url: whole, probe: null, whole: null, had: null });
  void read(id);
}

/** Changes a draft's choice and gets its new plan. */
export async function choose(id: string, patch: Partial<Choice>) {
  const draft = draftOf(id);
  if (!draft?.probe || !draft.choice) return;
  const choice = { ...draft.choice, ...patch };
  change(id, { choice });
  const plan = await core.plan(draft.probe, choice);
  // If the choice changed again while it waited, this plan is out of date.
  if (draftOf(id)?.choice === choice) change(id, { plan });
}

export const setFollow = (id: string, follow: boolean) => change(id, { follow });
export const reverse = (id: string, reversed: boolean) => change(id, { reversed });

/** Turns on or off the videos of a list, by their place from 0. */
export function markAll(id: string, on: (place: number) => boolean) {
  const draft = draftOf(id);
  if (draft) change(id, { marks: draft.marks.map((mark, place) => ({ ...mark, on: on(place) })) });
}

/** Sets the options that only one video of a list has. */
export function markOwn(id: string, place: number, own: Partial<Choice>) {
  const draft = draftOf(id);
  if (draft) change(id, { marks: draft.marks.with(place, { on: true, own }) });
}

export function removeDraft(id: string) {
  set({ drafts: state.drafts.filter((draft) => draft.id !== id), open: state.open?.id === id ? null : state.open });
}

/** The videos to download, each with its number. */
export function pickedOf({ list, marks, reversed }: Draft): Picked[] {
  const count = list?.entries.length ?? 0;
  const all = (list?.entries ?? []).map((entry, at) => ({ entry, place: reversed ? count - at : at + 1, own: marks[at].own, on: marks[at].on }));
  return (reversed ? all.reverse() : all).filter(({ on }) => on).map(({ entry, place, own }) => ({ entry, place, own }));
}

/** Starts a draft. If the app is still reading the link, it starts when it finishes. */
export function download(id: string, origin: Origin = {}) {
  const draft = draftOf(id);
  if (!draft || draft.trouble) return;
  const { probe, choice, list } = draft;
  if (!probe || !choice) return change(id, { armed: true });
  if (list) {
    const picked = pickedOf(draft);
    if (!picked.length && !draft.follow) return;
    void (async () => {
      // The videos you download when you start following a channel also count for its podcast and its limits.
      const from = draft.follow ? { ...origin, follow: await core.follow(list.kind, list.url, list.title, choice) } : origin;
      if (picked.length) await core.startList(list.title, probe.site, list.entries.length, picked, choice, from);
    })();
  } else void core.start(probe, choice, origin);
  removeDraft(id);
}

export const downloadAll = () => state.drafts.map((draft) => draft.id).forEach((id) => download(id));

// These only make sense for one link, so a recipe doesn't save them. The folder is checked apart.
const passing = ["name", "clips", "format", "tags", "recipe", "private", "folder"] satisfies (keyof Choice)[];

/** Applies a recipe to a draft, or removes it. The name, the clips and private mode don't change. */
export async function applyRecipe(id: string, recipe: string | null) {
  const draft = draftOf(id);
  if (!draft?.probe || !draft.choice) return;
  const { name, clips, private: hidden } = draft.choice;
  await choose(id, { ...(await core.withRecipe(draft.probe, recipe)), name, clips, private: hidden });
}

/** Saves a recipe with the options of a draft that differ from the default. */
export async function saveRecipe(id: string, name: string) {
  const draft = draftOf(id);
  if (!draft?.probe || !draft.choice) return;
  const { choice } = draft;
  const usual = await core.withRecipe(draft.probe, null);
  const keys = (Object.keys(choice) as (keyof Choice)[]).filter((key) => !(passing as string[]).includes(key));
  const different = Object.fromEntries(keys.filter((key) => JSON.stringify(choice[key]) !== JSON.stringify(usual[key])).map((key) => [key, choice[key]])) as Partial<Choice>;
  if (choice.folder !== usual.folder) different.folder = choice.folder;
  const recipe: Recipe = { id: newId(), name, choice: different, sites: [] };
  await saveSettings({ recipes: [...(state.settings?.recipes ?? []), recipe] });
  await choose(id, { recipe: recipe.id });
}
