import type { Choice, Engine, Follow, Found, Item, Job, Line, List, Notice, Origin, Picked, Plan, Probe, Ready, Settings, Tags } from "@/core/types";

export type Screen = "downloads" | "library" | "following" | "settings";

/** The calls that the window can make. The app's version talks to Rust, and `dev/fixture.ts` is a fake one for tests and design work. */
export type Core = {
  /** Whether the window is on the computer that downloads. A phone can't open that computer's files and folders. */
  local: boolean;
  /** Reads a link. It rejects with a `Trouble`. `all` reads a long list to its end. */
  read(url: string, all?: boolean): Promise<Ready>;
  /** Searches YouTube. */
  search(words: string): Promise<Ready>;
  /** Turns a text with several links or songs into a list. Null when it has none. */
  readText(text: string): Promise<Ready | null>;
  /** Asks you for a file with links and reads it. Null if you cancel. */
  readFile(): Promise<Ready | null>;
  /** Asks where to save a text and saves it. */
  saveText(name: string, text: string): Promise<void>;
  plan(probe: Probe, choice: Choice): Promise<Plan>;
  /** The choice for a link with a recipe. Null returns the default one. */
  withRecipe(probe: Probe, id: string | null): Promise<Choice>;
  /** Looks up a song in MusicBrainz. Null when it doesn't find it. */
  findTags(title: string, artist: string): Promise<Tags | null>;
  /** Keeps the password of one video until the app closes. */
  unlock(url: string, password: string): Promise<void>;

  start(probe: Probe, choice: Choice, origin?: Origin): Promise<void>;
  startList(title: string, site: string, count: number, picked: Picked[], choice: Choice, origin?: Origin): Promise<void>;
  /** Sets when a waiting download starts, in seconds since 1970. */
  schedule(id: string, at: number): Promise<void>;
  pause(id: string): Promise<void>;
  resume(id: string): Promise<void>;
  /** Tries again. `patch` changes the options that made it fail. */
  retry(id: string, patch?: Partial<Choice>): Promise<void>;
  remove(id: string): Promise<void>;
  /** Puts a waiting download before another one, first, or last. */
  move(id: string, before: string | "first" | "last"): Promise<void>;
  pauseAll(): Promise<void>;
  resumeAll(): Promise<void>;
  retryFailed(): Promise<void>;
  clearDone(): Promise<void>;
  /** Puts the computer to sleep when the queue is empty. */
  sleepAtTheEnd(on: boolean): Promise<void>;
  goPrivate(on: boolean): Promise<void>;
  onJobs(listen: (jobs: Job[]) => void): () => void;

  onLibrary(listen: (items: Item[]) => void): () => void;
  /** Moves the file, its subtitles and its cover to the Trash. */
  trash(id: string): Promise<void>;
  rename(id: string, name: string): Promise<void>;
  protect(id: string, on: boolean): Promise<void>;
  /** Adds the videos in a folder to the library and returns how many. */
  bring(folder: string): Promise<number>;
  /** Checks which videos are no longer online. */
  checkOriginals(): Promise<void>;
  transcript(id: string): Promise<Line[]>;
  /** The address of a file for the app's player. */
  play(path: string): Promise<string>;
  open(path: string): Promise<void>;
  reveal(path: string): Promise<void>;
  openLink(url: string): Promise<void>;

  onFollows(listen: (follows: Follow[]) => void): () => void;
  /** Starts following a channel or a list and returns its id. */
  follow(kind: List["kind"], url: string, title: string, choice: Choice): Promise<string>;
  saveFollow(follow: Follow): Promise<void>;
  unfollow(id: string): Promise<void>;
  /** Checks one channel for new videos, or all of them. */
  checkFollows(id?: string): Promise<void>;
  /** Asks you for a file with your subscriptions and follows its channels. Null if you cancel. */
  followFile(): Promise<number | null>;

  onSettings(listen: (settings: Settings) => void): () => void;
  save(settings: Settings): Promise<void>;
  savePassword(site: string, password: string): Promise<void>;
  exportSettings(): Promise<void>;
  importSettings(): Promise<void>;
  /** Resets the settings. It keeps the recipes, the accounts, the notifications and the language. */
  resetSettings(): Promise<void>;
  testNotice(notice: Notice): Promise<void>;
  /** The address of the page for the phone and the browser, with its key. Null while it's off. It rejects when the port is busy. */
  remoteAddress(): Promise<string | null>;
  /** The podcast address of a channel, or of the whole library with "all". Null while the page is off. */
  feedAddress(id: string): Promise<string | null>;
  onEngine(listen: (engine: Engine) => void): () => void;
  updateEngine(): Promise<void>;
  previousEngine(): Promise<void>;
  exportLog(): Promise<void>;

  /** Free bytes on the disk where a folder is. */
  space(folder: string): Promise<number | null>;
  pickFolder(): Promise<string | null>;
  pickFile(): Promise<string | null>;
  clipboard(): Promise<string | null>;
  /** The menu bar can open a screen. */
  onGo(listen: (screen: Screen) => void): () => void;
  /** Links sent from the browser or pasted from the menu bar icon. */
  onAdded(listen: (links: string[]) => void): () => void;
  /** Opens a page in another window, to find the videos it loads. */
  openFinder(url: string): Promise<void>;
  closeFinder(): Promise<void>;
  onFound(listen: (found: Found) => void): () => void;
  /** Remembers the page of a video. Many sites only give the video if you come from that page. */
  cameFrom(found: Found): Promise<void>;
};

let current: Core;

export function setCore(core: Core) {
  current = core;
}

export const core = new Proxy({} as Core, { get: (_, key) => current[key as keyof Core] });
