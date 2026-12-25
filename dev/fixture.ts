import type { Core } from "@/core/core";
import type { Choice, Engine, Entry, Follow, Item, Job, Line, List, Picture, Plan, Probe, Ready, Settings, Strip, Trouble } from "@/core/types";
import { kept } from "@/lib/clips";
import type { Screen } from "@/state";

// A core without Rust, for the design and the tests that count clicks. The real one is src-tauri/core.
// ?scene=empty starts with nothing, ?speed=20 downloads faster, ?still holds the downloads where they are and ?language=es speaks Spanish.

const at = (path: string) => new URL(`./fixtures/${path}`, import.meta.url).href;
const sheets = (name: string, count: number) => Array.from({ length: count }, (_, i) => at(`${name}-${i}.jpg`));

const bunnyStrip: Strip = { width: 160, height: 90, columns: 5, rows: 5, every: 4.961, sheets: sheets("bbb", 6) };
const sintelStrip: Strip = { width: 211, height: 90, columns: 5, rows: 5, every: 4.961, sheets: sheets("sintel", 8) };

const picture = (format: string, height: number, fps: number, codec: Picture["codec"], ext: string, bytes: number): Picture => ({ format, height, fps, codec, hdr: false, ext, bytes, hasSound: false });

const pictures = [
  picture("401", 2160, 60, "av1", "mp4", 701544095),
  picture("315", 2160, 60, "vp9", "webm", 1468852876),
  picture("400", 1440, 60, "av1", "mp4", 326069088),
  picture("308", 1440, 60, "vp9", "webm", 521880793),
  picture("299", 1080, 60, "h264", "mp4", 282209171),
  picture("399", 1080, 60, "av1", "mp4", 135906768),
  picture("303", 1080, 60, "vp9", "webm", 260930709),
  picture("298", 720, 60, "h264", "mp4", 159981757),
  picture("398", 720, 60, "av1", "mp4", 69635267),
  picture("135", 480, 30, "h264", "mp4", 32178329),
  picture("134", 360, 30, "h264", "mp4", 19844234),
  picture("133", 240, 30, "h264", "mp4", 9826041),
  picture("160", 144, 30, "h264", "mp4", 4541422),
];

const english = { format: "140", language: "en", original: true, codec: "aac" as const, kbps: 129, channels: 2, ext: "m4a", bytes: 10271496 };
const subtitles = (codes: string[], automatic: boolean) => codes.map((language) => ({ language, name: language, automatic }));

export const bunny: Probe = {
  url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ",
  item: null,
  id: "aqz-KE-bpKQ",
  site: "YouTube",
  title: "Big Buck Bunny 60fps 4K - Official Blender Foundation Short Film",
  author: "Blender",
  home: "https://www.youtube.com/@BlenderOfficial",
  duration: 635,
  thumbnail: at("bbb.jpg"),
  published: "2014-11-10",
  live: "no",
  pictures,
  sounds: [english],
  subtitles: subtitles(["en", "es", "fr", "de", "it", "pt"], true),
  chapters: [],
  strip: bunnyStrip,
  photos: null,
  from: null,
};

const sintel: Probe = {
  ...bunny,
  url: "https://www.youtube.com/watch?v=eRsGyueVLvQ",
  id: "eRsGyueVLvQ",
  title: "Sintel - Open Movie by Blender Foundation",
  duration: 888,
  thumbnail: at("sintel.jpg"),
  published: "2010-09-30",
  pictures: pictures.filter(({ height }) => height <= 1080),
  sounds: [english, ...["es", "fr", "de"].map((language, i) => ({ ...english, format: `140-${i + 1}`, language, original: false }))],
  subtitles: [...subtitles(["ar", "da", "de", "el", "en", "es", "fi", "fr", "it", "ja", "pt", "ru", "tr", "uk", "zh-Hans"], false), ...subtitles(["ca", "eu", "gl"], true)],
  chapters: [
    { title: "The gatekeeper", from: 0, to: 192 },
    { title: "Scales", from: 192, to: 470 },
    { title: "The cave", from: 470, to: 745 },
    { title: "Credits", from: 745, to: 888 },
  ],
  strip: sintelStrip,
  photos: null,
  from: null,
};

const song: Probe = {
  ...bunny,
  url: "https://soundcloud.com/blender/caminandes",
  id: "caminandes",
  site: "SoundCloud",
  title: "Caminandes theme",
  duration: 146,
  thumbnail: null,
  pictures: [],
  subtitles: [],
  strip: null,
};

/** A probe with the little that a list says. */
const light = (patch: Partial<Probe>): Probe => ({ ...bunny, pictures: [], sounds: [], subtitles: [], chapters: [], strip: null, ...patch });

const films = ["Big Buck Bunny", "Sintel", "Tears of Steel", "Cosmos Laundromat", "Caminandes: Gran Dillama", "Caminandes: Llamigos", "Glass Half", "Agent 327: Operation Barbershop", "Hero", "The Daily Dweebs", "Spring", "Coffee Run", "Sprite Fright", "Charge", "Wing It!", "Elephants Dream"];
const entries: Entry[] = films.map((title, i) => ({
  url: `https://www.youtube.com/watch?v=film-${i}`,
  item: null,
  id: `film-${i}`,
  title,
  author: "Blender",
  duration: 150 + ((i * 217) % 700),
  thumbnail: at(i % 2 ? "sintel.jpg" : "bbb.jpg"),
  published: null,
  kind: i === 11 ? "short" : "video",
  closed: i === 13,
  had: i === 1,
}));

export const settings: Settings = {
  folder: "/Users/me/Downloads",
  height: null,
  prefer: "compatible",
  sort: "none",
  date: "downloaded",
  parallel: 2,
  limit: null,
  pause: 0,
  lowPriority: false,
  offerClipboard: true,
  notify: true,
  browser: "none",
  cookiesFile: null,
  channel: "stable",
  ownYtdlp: null,
  ownFfmpeg: null,
  theme: "system",
  text: "normal",
  compact: false,
  recipes: [{ id: "podcast", name: "Podcast", choice: { take: "sound", soundFormat: "mp3", even: true }, sites: ["soundcloud.com"] }],
  quick: false,
  template: null,
  noEmoji: false,
  proxy: null,
  proxyUse: "always",
  proxySites: [],
  ip: "any",
  netrc: false,
  accounts: [],
  plugins: null,
  hours: null,
  followEvery: 6,
  notices: [],
  backup: null,
  language: "system",
  menuBar: true,
  dock: true,
  awake: true,
  atLogin: false,
  remote: { on: false, network: false, port: 8765, key: "a1b2c3" },
};

export const usual =(probe: Probe): Choice => ({
  take: probe.pictures.length || !probe.sounds.length ? "video" : "sound",
  height: settings.height,
  prefer: settings.prefer,
  format: null,
  container: "auto",
  soundFormat: "original",
  languages: [],
  subtitles: null,
  clips: [],
  exact: false,
  folder: settings.folder,
  sort: settings.sort,
  name: null,
  date: settings.date,
  template: null,
  noEmoji: false,
  number: false,
  tags: { title: "", artist: "", album: "", year: "", genre: "" },
  squareCover: false,
  split: false,
  join: false,
  mark: [],
  cut: [],
  target: "none",
  shape: "original",
  even: false,
  noSilence: false,
  tempo: 1,
  extras: [],
  fromStart: false,
  private: false,
  after: "nothing",
  script: null,
  watched: false,
  args: [],
  recipe: null,
});

/** Close to what `choice.rs` works out, enough to see sizes change. `tests/real.spec.ts` compares them. */
export function plan(probe: Probe, choice: Choice): Plan {
  const rank = { compatible: ["h264", "h265", "av1", "vp9"], quality: ["av1", "vp9", "h265", "h264"], small: ["av1", "h265", "vp9", "h264"] }[choice.prefer];
  const best = (height: number) => probe.pictures.filter((one) => one.height === height).sort((a, b) => rank.indexOf(a.codec) - rank.indexOf(b.codec))[0];
  const heights = [...new Set(probe.pictures.map((one) => one.height))].sort((a, b) => b - a);
  const sounds = choice.languages.length ? probe.sounds.filter((one) => choice.languages.includes(one.language!)) : probe.sounds.filter((one) => one.original);
  const part = probe.duration ? (kept(choice.clips) ?? probe.duration) / probe.duration : 1;
  const soundBytes = sounds.reduce((total, one) => total + (one.bytes ?? 0), 0);
  const size = (one: Picture | null) => Math.round(((one?.bytes ?? 0) + soundBytes) * part);
  // Until you name a height, "plays anywhere" stops at the largest one in H.264.
  const fits = (height: number) => (choice.height ? height <= choice.height : choice.prefer !== "compatible" || best(height).codec === "h264");
  const chosen = choice.take === "sound" || !heights.length ? null : (probe.pictures.find((one) => one.format === choice.format) ?? best(heights.find(fits) ?? heights.at(choice.height ? -1 : 0)!));
  const ext = chosen ? (choice.container === "auto" ? "mp4" : choice.container) : choice.soundFormat === "original" ? "m4a" : choice.soundFormat;
  return {
    bytes: size(chosen) || null,
    picture: chosen,
    sounds,
    ext,
    out: choice.target === "gif" ? "gif" : choice.target === "editing" ? "mov" : ext,
    qualities: (choice.take === "sound" ? [] : heights).map((height) => ({ height, fps: best(height).fps, hdr: false, bytes: size(best(height)) })),
    containers: ["auto", "mp4", "mkv", "webm"],
    command: ["yt-dlp", "-f", `${chosen ? `${chosen.format}+` : ""}${sounds.map((one) => one.format).join("+")}`, "-o", `${probe.title}.%(ext)s`, "--", probe.url],
  };
}

const later = <T>(value: T, ms = 700) => new Promise<T>((resolve) => window.setTimeout(() => resolve(structuredClone(value)), ms));
const trouble = (kind: Trouble["kind"], detail: string): Trouble => ({ kind, detail });

/** A value that tells who listens when it changes. */
function live<T>(value: T) {
  const listeners = new Set<(value: T) => void>();
  return {
    get: () => value,
    set(next: T) {
      value = next;
      listeners.forEach((listen) => listen(value));
    },
    on(listen: (value: T) => void) {
      listeners.add(listen);
      listen(value);
      return () => void listeners.delete(listen);
    },
  };
}

/** A list of things with an id. */
function many<T extends { id: string }>(first: T[]) {
  const all = live(first);
  return {
    ...all,
    change: (id: string, patch: Partial<T>) => all.set(all.get().map((one) => (one.id === id ? { ...one, ...patch } : one))),
    drop: (id: string) => all.set(all.get().filter((one) => one.id !== id)),
    add: (...news: T[]) => all.set([...all.get(), ...news]),
  };
}

function job(id: string, probe: Probe, patch: Partial<Job> = {}, choice: Partial<Choice> = {}): Job {
  const chosen = { ...usual(probe), ...choice };
  return { id, probe, choice: chosen, state: "waiting", step: "starting", bytes: 0, total: plan(probe, chosen).bytes, speed: null, left: null, trouble: null, retryAt: null, files: [], part: null, list: null, startAt: null, follow: null, ...patch };
}

const now = () => Math.floor(Date.now() / 1000);
const ago = (days: number) => now() - days * 86400;
const item = (id: string, probe: Probe, patch: Partial<Item>): Item => ({
  id,
  url: probe.url,
  site: probe.site,
  title: probe.title,
  author: probe.author,
  duration: probe.duration,
  thumbnail: probe.thumbnail,
  kind: "video",
  quality: "1080p60",
  path: `/Users/me/Downloads/${probe.title}.mp4`,
  files: [`/Users/me/Downloads/${probe.title}.mp4`],
  bytes: 292480667,
  finished: ago(0),
  missing: false,
  key: `${probe.site} ${probe.id}`,
  follow: null,
  published: probe.published,
  protected: false,
  gone: false,
  ...patch,
});

const follow = (id: string, title: string, patch: Partial<Follow> = {}): Follow => ({
  id,
  kind: "channel",
  url: `https://www.youtube.com/@${id}`,
  title,
  thumbnail: null,
  choice: usual(bunny),
  rules: { noShorts: true, noLives: false, noMembers: true, with: "", without: "", from: null, shortest: null, longest: null, perDay: null },
  keep: { count: null, days: null },
  paused: false,
  quiet: false,
  begun: true,
  checked: now() - 3600,
  today: 0,
  counted: "",
  trouble: null,
  ...patch,
});

const words = ["Somewhere in the mountains", "a girl looks for her dragon", "This blade has a dark past", "It has shed much innocent blood", "You’re a fool for traveling alone", "so completely unprepared", "You’re lucky your blood’s still flowing", "Thank you", "So, what brings you to the land of the gatekeepers?", "I’m searching for someone", "Someone very dear? A kindred spirit?", "A dragon"];
const lines: Line[] = words.map((said, i) => ({ from: 60 + i * 9, to: 66 + i * 9, words: said }));

type Live<T> = { get: () => T; set: (value: T) => void };

/** What a test can change while the window is open: what the core tells it, and each of its answers in `core`. */
export type Pretend = { core: Core; jobs: Live<Job[]>; follows: Live<Follow[]>; engine: Live<Engine>; added: Live<string[]>; place: Live<Screen> };

declare global {
  interface Window {
    /** All that the window asked the core for, in order. */
    asked: [name: string, ...args: unknown[]][];
    pretend: Pretend;
  }
}

/** Opens the core to the tests, in `window.asked` and `window.pretend`. */
function open(pretend: Pretend): Core {
  const asked: Window["asked"] = [];
  Object.assign(window, { asked, pretend });
  const { core } = pretend;
  return new Proxy(core, {
    get(_, key) {
      const answer = core[key as keyof Core];
      if (typeof answer !== "function" || String(key).startsWith("on")) return answer;
      return (...args: unknown[]) => {
        asked.push(structuredClone([String(key), ...args]));
        // Looked up now, because a test can change the answer after the window took the function.
        return (core[key as keyof Core] as (...args: unknown[]) => unknown)(...args);
      };
    },
  });
}

export function fixture(): Core {
  const params = new URLSearchParams(location.search);
  const busy = params.get("scene") !== "empty";
  const speed = Number(params.get("speed") ?? 1) * 9_000_000;
  const still = params.has("still");
  const refused = trouble("blocked", "ERROR: unable to download video data: HTTP Error 403: Forbidden");
  const tonight = Math.floor(new Date().setHours(26, 0, 0, 0) / 1000);

  const jobs = many<Job>(
    busy
      ? [
          job("a", sintel, { state: "running", step: "picture", bytes: 96_000_000 }, { clips: [{ from: 192, to: 742 }] }),
          job("b", song, { state: "running", step: "sound", bytes: 2_000_000 }, { soundFormat: "mp3" }),
          job("c", { ...bunny, title: "Tears of Steel, Blender’s fourth open movie" }, { state: "failed", trouble: refused }),
          job("d", bunny, { list: { title: "Open movies", place: 4, count: 16 } }, { height: 1080 }),
          job("e", { ...sintel, title: "Sintel, the making of" }, { startAt: tonight }),
          job("f", { ...bunny, title: "Big Buck Bunny, trailer" }, { state: "done", files: ["/Users/me/Downloads/trailer.mp4"] }, { height: 720 }),
        ]
      : [],
  );
  const library = many<Item>(
    busy
      ? [
          item("1", bunny, { title: "Big Buck Bunny, trailer", quality: "720p60", bytes: 170253253, follow: "blender" }),
          item("2", sintel, { finished: ago(1), protected: true, follow: "blender" }),
          item("3", song, { kind: "sound", quality: "MP3", bytes: 5_840_000, finished: ago(3) }),
          item("4", { ...bunny, title: "Cosmos Laundromat" }, { finished: ago(9), missing: true }),
          item("5", { ...sintel, title: "Sintel, the soundtrack", author: "Jan Morgenstern" }, { kind: "sound", quality: "FLAC", bytes: 91_300_000, finished: ago(12), gone: true }),
        ]
      : [],
  );
  const follows = many<Follow>(
    busy
      ? [
          follow("blender", "Blender Studio", { thumbnail: at("sintel.jpg"), keep: { count: 20, days: null }, rules: { ...follow("", "").rules, from: "2026-01-01", perDay: 3 } }),
          follow("orange", "Orange Open Movies", { paused: true }),
          follow("closed", "Peach", { trouble: trouble("gone", "ERROR: [youtube:tab] This channel does not exist.") }),
        ]
      : [],
  );
  const saved = live<Settings>({ ...settings, language: params.get("language") === "es" ? "es" : "system" });
  const engine = live<Engine>({ state: "ready", progress: null, ytdlp: "2026.12.12", deno: "2.9.10", ffmpeg: "9.1", previous: "2026.11.23", gallery: null, burns: true, trouble: null });
  const stopped = { speed: null, left: null };
  const added = live<string[]>([]);
  const place = live<Screen>("downloads");

  window.setInterval(() => {
    let running = jobs.get().filter((one) => one.state === "running").length;
    const next = jobs.get().map((one): Job => {
      if (one.state === "waiting" && !one.startAt && running < saved.get().parallel) {
        running++;
        return { ...one, state: "running", step: "picture" };
      }
      if (one.state !== "running") return one;
      const total = one.total ?? 90_000_000;
      const rate = still ? speed : speed * (0.85 + 0.3 * Math.random());
      const bytes = still ? one.bytes : one.bytes + rate / 4;
      if (bytes < total) return { ...one, total, bytes, speed: rate, left: (total - bytes) / speed, step: one.choice.take === "sound" || bytes > total * 0.93 ? "sound" : "picture" };
      const title = one.choice.name ?? one.probe.title;
      const path = `${one.choice.folder}/${title}.mp4`;
      if (!one.choice.private) library.set([item(one.id, bunny, { ...one.probe, title, path, bytes: total }), ...library.get()]);
      return { ...one, ...stopped, bytes: total, state: "done", files: [path] };
    });
    if (next.some((one, i) => one !== jobs.get()[i])) jobs.set(next);
  }, 250);

  function chosen(probe: Probe, id: string | null): Choice {
    const { folder, height, recipes } = saved.get();
    return { ...usual(probe), folder, height, ...recipes.find((one) => one.id === id)?.choice, recipe: id };
  }

  function ready(probe: Probe, list: List | null = null, patch: Partial<Choice> = {}): Ready {
    const recipe = saved.get().recipes.find(({ sites }) => sites.some((site) => probe.url.includes(site)));
    const choice = { ...chosen(probe, recipe?.id ?? null), ...patch };
    return { probe, choice, plan: plan(probe, choice), list, had: library.get().find((one) => one.url === probe.url && !one.missing)?.path ?? null, whole: probe.url.includes("&list=") ? "https://www.youtube.com/playlist?list=open" : null };
  }

  const listOf = (kind: List["kind"], url: string, title: string, some = entries): Ready =>
    ready(light({ url, id: title, title, thumbnail: some[0].thumbnail, duration: null }), { kind, url, title, entries: some, more: kind === "channel" }, kind === "search" ? {} : { number: kind === "list", sort: "list" });

  const core: Core = {
    async read(url) {
      if (url.includes("drm")) throw await later(trouble("protected", "ERROR: [DRM] The requested site is known to use DRM protection. It will NOT be supported."));
      if (url.includes("private")) throw await later(trouble("login", "ERROR: [youtube] Private video. Sign in if you've been granted access to this video."));
      if (url.includes("password")) throw await later(trouble("password", "ERROR: [vimeo] This video is protected by a password, use the --video-password option"));
      if (url.includes("unknown")) throw await later(trouble("unsupported", `ERROR: Unsupported URL: ${url}`));
      if (url.includes("premiere")) throw await later(trouble("upcoming", "ERROR: [youtube] Premieres in 3 hours"));
      if (url.includes("/playlist")) return later(listOf("list", url, "Open movies"));
      if (url.includes("/@")) return later(listOf("channel", url, "Blender Studio"));
      if (url.includes("photos")) return later(ready(light({ url, title: "The harbour at night", site: "Flickr", duration: null, photos: 9 })));
      if (url.includes("live")) return later(ready({ ...bunny, url, title: "Blender Conference, main stage", live: "now", duration: null, strip: null }));
      return later(ready({ ...(url.includes("soundcloud") ? song : url.includes("eRsGyueVLvQ") ? sintel : bunny), url }));
    },
    search: (said) => later(listOf("search", "ytsearch", said, entries.slice(0, 8))),
    async readText(text) {
      const links = text.match(/https?:\/\/\S+/g) ?? [];
      return links.length ? listOf("links", "links", `${links.length} links`, links.map((url, i) => ({ ...entries[i % entries.length], url, had: false, closed: false }))) : null;
    },
    // ?phone shows the window as a phone sees it.
    local: !params.has("phone"),
    readFile: async () => listOf("links", "links", "links.txt", entries.slice(0, 5)),
    saveText: async () => {},
    plan: async (probe, choice) => plan(probe, choice),
    withRecipe: async (probe, id) => chosen(probe, id),
    findTags: (title) => later({ title: title.split(" - ")[0], artist: "Jan Morgenstern", album: "Sintel", year: "2010", genre: "soundtrack" }),
    unlock: async () => {},

    start: async (probe, choice, origin) => jobs.add(job(crypto.randomUUID(), probe, { state: origin?.paused ? "paused" : "waiting", startAt: origin?.startAt ?? null }, choice)),
    startList: async (title, _site, count, picked, choice, origin) =>
      jobs.add(...picked.map(({ entry, place, own }) => job(crypto.randomUUID(), light(entry as Partial<Probe>), { state: origin?.paused ? "paused" : "waiting", startAt: origin?.startAt ?? null, list: { title, place, count } }, { ...choice, ...own }))),
    schedule: async (id, startAt) => jobs.change(id, { startAt }),
    pause: async (id) => jobs.change(id, { state: "paused", ...stopped }),
    resume: async (id) => jobs.change(id, { state: "waiting", startAt: null }),
    retry: async (id, patch) => jobs.set(jobs.get().map((one) => (one.id === id ? { ...one, state: "waiting", trouble: null, retryAt: null, choice: { ...one.choice, ...patch } } : one))),
    remove: async (id) => jobs.drop(id),
    async move(id, before) {
      const moved = jobs.get().find((one) => one.id === id)!;
      const rest = jobs.get().filter((one) => one.id !== id);
      const to = before === "last" ? rest.length : rest.findIndex((one) => (before === "first" ? one.state === "waiting" : one.id === before));
      jobs.set(rest.toSpliced(to < 0 ? rest.length : to, 0, moved));
    },
    pauseAll: async () => jobs.set(jobs.get().map((one) => (one.state === "running" || one.state === "waiting" ? { ...one, state: "paused", ...stopped } : one))),
    resumeAll: async () => jobs.set(jobs.get().map((one) => (one.state === "paused" ? { ...one, state: "waiting" } : one))),
    retryFailed: async () => jobs.set(jobs.get().map((one) => (one.state === "failed" ? { ...one, state: "waiting", trouble: null, retryAt: null } : one))),
    clearDone: async () => jobs.set(jobs.get().filter((one) => one.state !== "done")),
    sleepAtTheEnd: async () => {},
    goPrivate: async () => {},
    onJobs: jobs.on,

    onLibrary: library.on,
    trash: async (id) => library.drop(id),
    rename: async (id, title) => library.change(id, { title }),
    protect: async (id, on) => library.change(id, { protected: on }),
    bring: async () => 12,
    checkOriginals: async () => {},
    transcript: async (id) => (library.get().find((one) => one.id === id)?.url === sintel.url ? lines : []),
    play: async () => at("clip.mp4"),
    open: async () => {},
    reveal: async () => {},
    openLink: async () => {},

    onFollows: follows.on,
    async follow(kind, url, title, choice) {
      const one = follow(crypto.randomUUID(), title, { kind, url, choice, thumbnail: at("bbb.jpg") });
      follows.add(one);
      return one.id;
    },
    saveFollow: async (one) => follows.change(one.id, one),
    unfollow: async (id) => follows.drop(id),
    checkFollows: async (id) => follows.set(follows.get().map((one) => (!id || one.id === id ? { ...one, checked: now(), trouble: null } : one))),
    async followFile() {
      follows.add(follow(crypto.randomUUID(), "Ton Roosendaal"));
      return 1;
    },

    onSettings: saved.on,
    save: async (next) => saved.set(next),
    savePassword: async () => {},
    exportSettings: async () => {},
    importSettings: async () => {},
    resetSettings: async () => saved.set(settings),
    testNotice: () => later(undefined),
    async remoteAddress() {
      const { on, network, port, key } = saved.get().remote;
      return on ? `http://${network ? "192.168.1.20" : "127.0.0.1"}:${port}/#key=${key || "d4e5f6"}` : null;
    },
    feedAddress: async (id) => (saved.get().remote.on ? `http://127.0.0.1:8765/feed/${id}.xml?key=a1b2c3` : null),
    onEngine: engine.on,
    async updateEngine() {
      engine.set({ ...engine.get(), state: "checking" });
      await later(null, 900);
      engine.set({ ...engine.get(), state: "ready" });
    },
    previousEngine: async () => engine.set({ ...engine.get(), ytdlp: engine.get().previous, previous: engine.get().ytdlp }),
    exportLog: async () => {},

    space: async () => 43_000_000_000,
    pickFolder: async () => "/Users/me/Movies",
    pickFile: async () => "/Users/me/cookies.txt",
    clipboard: () => navigator.clipboard.readText().catch(() => null),
    onGo: place.on,
    onAdded: added.on,
    openFinder: async () => {},
    closeFinder: async () => {},
    cameFrom: async () => {},
    onFound(tell) {
      const timer = setTimeout(() => tell({ url: "https://cdn.fake.test/films/spring/master.m3u8?token=1", page: "https://fake.test/unknown", title: "Spring" }), 600);
      return () => clearTimeout(timer);
    },
  };
  return open({ core, jobs, follows, engine, added, place });
}
