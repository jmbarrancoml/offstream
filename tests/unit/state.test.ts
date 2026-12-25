import * as fc from "fast-check";
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { Core } from "@/core/core";
import type { Choice, Entry, List, Plan, Ready, Settings } from "@/core/types";
import { bunny, settings, usual } from "../../dev/fixture";

type App = typeof import("@/state");
type Now = Parameters<Parameters<App["useApp"]>[0]>[0];

const url = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";
const plan = { picture: null, sounds: [], bytes: 1, ext: "mp4", out: "mp4", qualities: [] } as unknown as Plan;
const ready = (patch: Partial<Ready> = {}): Ready => ({ probe: { ...bunny, url }, choice: usual(bunny), plan, list: null, had: null, whole: null, ...patch });
const entry = (title: string, patch: Partial<Entry> = {}): Entry => ({ url: `https://youtu.be/${title}`, item: null, id: title, title, author: null, duration: 60, thumbnail: null, published: null, kind: "video", closed: false, had: false, ...patch });
const listOf = (entries: Entry[], kind: List["kind"] = "list"): List => ({ kind, url: "https://www.youtube.com/playlist?list=1", title: "Films", entries, more: false });

/** A new copy of the state, joined to a core that does what the test says. */
async function open(parts: Partial<Core>, change: Partial<Settings> = {}) {
  vi.resetModules();
  const { setCore } = await import("@/core/core");
  const quiet = () => () => {};
  const fake = {
    onJobs: quiet, onLibrary: quiet, onFollows: quiet, onEngine: quiet, onGo: quiet, onAdded: quiet,
    onSettings: (tell: (settings: Settings) => void) => (tell({ ...settings, ...change }), () => {}),
    read: vi.fn(async () => ready()),
    readText: vi.fn(async () => ready()),
    search: vi.fn(async () => ready()),
    plan: vi.fn(async () => plan),
    start: vi.fn(async () => {}),
    startList: vi.fn(async () => {}),
    follow: vi.fn(async () => {}),
    save: vi.fn(async () => {}),
    withRecipe: vi.fn(async () => usual(bunny)),
    ...parts,
  };
  setCore(fake as unknown as Core);
  const app: App = await import("@/state");
  let now!: Now;
  const Look = () => ((now = app.useApp((state) => state)), null);
  await act(async () => createRoot(document.createElement("div")).render(createElement(Look)));
  await act(async () => void app.connect());
  return { app, core: fake, now: () => now, draft: () => now.drafts[0], do: (work: () => unknown) => act(async () => void (await work())) };
}

beforeEach(() => void vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true));

describe("the links in a text", async () => {
  const { app } = await open({});

  test.each([
    ["youtu.be/abc", ["https://youtu.be/abc"]],
    ["Look: https://vimeo.com/1, it's good", ["https://vimeo.com/1"]],
    ["(see https://vimeo.com/1).", ["https://vimeo.com/1"]],
    ["https://en.wikipedia.org/wiki/Sintel_(film).", ["https://en.wikipedia.org/wiki/Sintel_(film)"]],
    ['<a href="https://vimeo.com/1">one</a>', ["https://vimeo.com/1"]],
    [`${url}\n${url}`, [url]],
    ["HTTPS://VIMEO.COM/1", ["HTTPS://VIMEO.COM/1"]],
    ["open movies", []],
    ["version 1.2/3", []],
    ["", []],
  ])("%j", (text, links) => expect(app.linksIn(text)).toEqual(links));

  test("finds the ones that are there, among any words", () =>
    fc.assert(
      fc.property(fc.uniqueArray(fc.webUrl().filter((one) => !/['"<>]|[.,;:!?)\]]$/.test(one)), { maxLength: 6 }), (links) => {
        expect(app.linksIn(links.join("\n"))).toEqual(links);
      }),
    ));
});

describe("a link", () => {
  test("is read, and a download takes it out of the way", async () => {
    const { app, core, draft, now, do: run } = await open({});
    await run(() => app.addLinks(url));
    expect(draft()).toMatchObject({ url, probe: { title: bunny.title }, trouble: null });
    await run(() => app.download(draft().id));
    expect(core.start).toHaveBeenCalledOnce();
    expect(now().drafts).toEqual([]);
  });

  test("the same one twice is one", async () => {
    const { app, now, do: run } = await open({});
    await run(() => app.addLinks(url));
    await run(() => app.addLinks(url));
    expect(now().drafts).toHaveLength(1);
  });

  test("four at once go in one card", async () => {
    const { app, core, now, do: run } = await open({});
    await run(() => app.addLinks([1, 2, 3, 4].map((n) => `https://vimeo.com/${n}`).join("\n")));
    expect(core.readText).toHaveBeenCalledOnce();
    expect(core.read).not.toHaveBeenCalled();
    expect(now().drafts).toHaveLength(1);
  });

  test("Enter before it is read starts it when it arrives, once", async () => {
    let arrive!: (ready: Ready) => void;
    const { app, core, draft, do: run } = await open({ read: () => new Promise((done) => (arrive = done)) });
    await run(() => app.addLinks(url));
    await run(() => app.download(draft().id));
    expect(core.start).not.toHaveBeenCalled();
    expect(draft().armed).toBe(true);
    await run(() => arrive(ready()));
    expect(core.start).toHaveBeenCalledOnce();
  });

  test("one that you took out while it was read doesn't come back", async () => {
    let arrive!: (ready: Ready) => void;
    const { app, core, draft, now, do: run } = await open({ read: () => new Promise((done) => (arrive = done)) });
    await run(() => app.addLinks(url));
    await run(() => app.removeDraft(draft().id));
    await run(() => arrive(ready()));
    expect(now().drafts).toEqual([]);
    expect(core.start).not.toHaveBeenCalled();
  });

  test("one that fails says why, and Enter doesn't start it later", async () => {
    const read = vi.fn<Core["read"]>().mockRejectedValueOnce({ kind: "login", detail: "Sign in" }).mockResolvedValue(ready());
    const { app, core, draft, do: run } = await open({ read });
    await run(() => {
      app.addLinks(url);
    });
    expect(draft().trouble).toEqual({ kind: "login", detail: "Sign in" });
    await run(() => app.download(draft().id));
    expect(core.start).not.toHaveBeenCalled();
    await run(() => app.read(draft().id));
    expect(draft()).toMatchObject({ trouble: null, probe: { title: bunny.title } });
    expect(core.start).not.toHaveBeenCalled();
  });
});

describe("the quick mode", () => {
  test("downloads without asking", async () => {
    const { app, core, do: run } = await open({}, { quick: true });
    await run(() => app.addLinks(url));
    expect(core.start).toHaveBeenCalledOnce();
  });

  test.each([
    ["a list", { list: listOf([entry("a")]) }],
    ["a video that you have", { had: "/Users/me/film.mp4" }],
  ])("asks about %s", async (_, patch) => {
    const { app, core, now, do: run } = await open({ read: async () => ready(patch) }, { quick: true });
    await run(() => app.addLinks(url));
    expect(now().drafts).toHaveLength(1);
    expect(core.start).not.toHaveBeenCalled();
    expect(core.startList).not.toHaveBeenCalled();
  });
});

describe("a list", () => {
  const entries = [entry("a"), entry("b", { had: true }), entry("c"), entry("d", { closed: true })];

  test("starts with what you don't have, and never with what is closed", async () => {
    const { app, core, draft, do: run } = await open({ read: async () => ready({ list: listOf(entries) }) });
    await run(() => app.addLinks(url));
    expect(draft().marks.map(({ on }) => on)).toEqual([true, false, true, false]);
    await run(() => app.download(draft().id));
    const [title, site, all, picked] = vi.mocked(core.startList).mock.calls[0] as unknown as Parameters<Core["startList"]>;
    expect([title, site, all]).toEqual(["Films", bunny.site, 4]);
    expect(picked.map(({ entry: { title }, place }) => [title, place])).toEqual([["a", 1], ["c", 3]]);
  });

  test("the results of a search start with none", async () => {
    const { app, core, draft, now, do: run } = await open({ search: async () => ready({ list: listOf(entries, "search") }) });
    await run(() => app.look("films"));
    expect(draft().marks.some(({ on }) => on)).toBe(false);
    await run(() => app.download(draft().id));
    expect(core.startList).not.toHaveBeenCalled();
    expect(now().drafts).toHaveLength(1);
  });

  test("backwards, the last one is number 1", async () => {
    const { app, draft, do: run } = await open({ read: async () => ready({ list: listOf(entries) }) });
    await run(() => app.addLinks(url));
    await run(() => app.reverse(draft().id, true));
    expect(app.pickedOf(draft()).map(({ entry: { title }, place }) => [title, place])).toEqual([["c", 2], ["a", 4]]);
  });

  test("a video can have a choice of its own, and that turns it on", async () => {
    const { app, draft, do: run } = await open({ read: async () => ready({ list: listOf(entries) }) });
    await run(() => app.addLinks(url));
    await run(() => app.markOwn(draft().id, 1, { height: 480 }));
    expect(app.pickedOf(draft()).map(({ entry: { title }, own }) => [title, own])).toEqual([["a", {}], ["b", { height: 480 }], ["c", {}]]);
  });

  test("you can follow it without taking anything now", async () => {
    const { app, core, draft, now, do: run } = await open({ read: async () => ready({ list: listOf(entries, "channel") }) });
    await run(() => app.addLinks(url));
    await run(() => app.markAll(draft().id, () => false));
    await run(() => app.setFollow(draft().id, true));
    await run(() => app.download(draft().id));
    expect(core.startList).not.toHaveBeenCalled();
    expect(core.follow).toHaveBeenCalledOnce();
    expect(now().drafts).toEqual([]);
  });
});

describe("the choice", () => {
  test("a plan that arrives late doesn't change the one of what you chose after", async () => {
    const arrive: ((plan: Plan) => void)[] = [];
    const { app, draft, do: run } = await open({ plan: () => new Promise((done) => arrive.push(done)) });
    await run(() => app.addLinks(url));
    const { id } = draft();
    await run(() => {
      void app.choose(id, { height: 480 });
      void app.choose(id, { height: 1080 });
    });
    await run(() => arrive[1]({ ...plan, bytes: 1080 }));
    await run(() => arrive[0]({ ...plan, bytes: 480 }));
    expect(draft()).toMatchObject({ choice: { height: 1080 }, plan: { bytes: 1080 } });
  });

  test("a recipe keeps what is different, and nothing that is only of this video", async () => {
    const { app, core, draft, now, do: run } = await open({});
    await run(() => app.addLinks(url));
    await run(() => app.choose(draft().id, { height: 480, name: "One", clips: [{ from: 0, to: 5 }], private: true }));
    await run(() => app.saveRecipe(draft().id, "Small"));
    const [recipe] = now().settings!.recipes.slice(-1);
    expect(recipe).toMatchObject({ name: "Small", choice: { height: 480 }, sites: [] });
    expect(Object.keys(recipe.choice)).toEqual(["height"]);
    expect(core.save).toHaveBeenCalledOnce();
    expect(draft().choice).toMatchObject({ recipe: recipe.id, name: "One" });
  });

  test("putting a recipe keeps the name, the clips and the private mode of this video", async () => {
    const mine: Partial<Choice> = { name: "One", clips: [{ from: 0, to: 5 }], private: true };
    const { app, draft, do: run } = await open({ withRecipe: async () => ({ ...usual(bunny), height: 480, recipe: "small" }) });
    await run(() => app.addLinks(url));
    await run(() => app.choose(draft().id, mine));
    await run(() => app.applyRecipe(draft().id, "small"));
    expect(draft().choice).toMatchObject({ ...mine, height: 480, recipe: "small" });
  });
});
