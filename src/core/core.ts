import type { Choice, Engine, Follow, Found, Item, Job, Line, List, Notice, Origin, Picked, Plan, Probe, Ready, Settings, Tags } from "@/core/types";

export type Screen = "downloads" | "library" | "following" | "settings";

/** Everything the window can ask for. The real one talks to Rust and `dev/fixture.ts` stands in for it in a browser. */
export type Core = {
  /** Whether the window is on the computer that downloads. From a phone, the files and folders of that computer are out of reach. */
  local: boolean;
  /** Reads a link. It rejects with a `Trouble`. `all` reads a long list to its end. */
  read(url: string, all?: boolean): Promise<Ready>;
  /** Looks for videos on YouTube. */
  search(words: string): Promise<Ready>;
  /** Turns a text with several links or songs into a list. Null when it has none. */
  readText(text: string): Promise<Ready | null>;
  /** Asks for a file with links and reads it. Null when you close the question. */
  readFile(): Promise<Ready | null>;
  /** Asks where to save a text and saves it. */
  saveText(name: string, text: string): Promise<void>;
  plan(probe: Probe, choice: Choice): Promise<Plan>;
  /** The choice that a recipe gives for a link. Null gives the usual one. */
  withRecipe(probe: Probe, id: string | null): Promise<Choice>;
  /** Looks up a song in MusicBrainz. Null when it has nothing like it. */
  findTags(title: string, artist: string): Promise<Tags | null>;
  /** Keeps the password of one video until the app closes. */
  unlock(url: string, password: string): Promise<void>;

  start(probe: Probe, choice: Choice, origin?: Origin): Promise<void>;
  startList(title: string, site: string, count: number, picked: Picked[], choice: Choice, origin?: Origin): Promise<void>;
  /** Makes a waiting download wait until a moment, in seconds since 1970. */
  schedule(id: string, at: number): Promise<void>;
  pause(id: string): Promise<void>;
  resume(id: string): Promise<void>;
  /** Tries again, with something changed when that is what failed. */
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
  /** Adds to the library the videos of a folder. Gives how many. */
  bring(folder: string): Promise<number>;
  /** Looks for the videos that their site doesn't have any more. */
  checkOriginals(): Promise<void>;
  transcript(id: string): Promise<Line[]>;
  /** The address that the player of the window can read. */
  play(path: string): Promise<string>;
  open(path: string): Promise<void>;
  reveal(path: string): Promise<void>;
  openLink(url: string): Promise<void>;

  onFollows(listen: (follows: Follow[]) => void): () => void;
  /** Starts following a channel or a list. Gives its id. */
  follow(kind: List["kind"], url: string, title: string, choice: Choice): Promise<string>;
  saveFollow(follow: Follow): Promise<void>;
  unfollow(id: string): Promise<void>;
  /** Looks for new videos now, in one or in all. */
  checkFollows(id?: string): Promise<void>;
  /** Follows the channels of a file with your subscriptions. Null when you close the question. */
  followFile(): Promise<number | null>;

  onSettings(listen: (settings: Settings) => void): () => void;
  save(settings: Settings): Promise<void>;
  savePassword(site: string, password: string): Promise<void>;
  exportSettings(): Promise<void>;
  importSettings(): Promise<void>;
  /** Goes back to the first settings. The recipes and the accounts stay. */
  resetSettings(): Promise<void>;
  testNotice(notice: Notice): Promise<void>;
  /** The page for the phone and the browser, with its key. Null while it is off. It rejects when the port is busy. */
  remoteAddress(): Promise<string | null>;
  /** The address of a channel for a podcast app, or of everything with "all". Null while the page is off. */
  feedAddress(id: string): Promise<string | null>;
  onEngine(listen: (engine: Engine) => void): () => void;
  updateEngine(): Promise<void>;
  previousEngine(): Promise<void>;
  exportLog(): Promise<void>;

  /** Bytes left on the disk of a folder. */
  space(folder: string): Promise<number | null>;
  pickFolder(): Promise<string | null>;
  pickFile(): Promise<string | null>;
  clipboard(): Promise<string | null>;
  /** The menu bar can send you to a screen. */
  onGo(listen: (screen: Screen) => void): () => void;
  /** Links that arrive from the browser, or from the icon of the menu bar. */
  onAdded(listen: (links: string[]) => void): () => void;
  /** Opens a page in a window of its own, to find the videos that it loads. */
  openFinder(url: string): Promise<void>;
  closeFinder(): Promise<void>;
  onFound(listen: (found: Found) => void): () => void;
  /** Remembers the page of a video, because many sites only give it to who comes from there. */
  cameFrom(found: Found): Promise<void>;
};

let current: Core;

export function setCore(core: Core) {
  current = core;
}

export const core = new Proxy({} as Core, { get: (_, key) => current[key as keyof Core] });
