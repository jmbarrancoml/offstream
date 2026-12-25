// The shapes that cross between the core (Rust, src-tauri/core) and the window. Keep both sides the same.

export type Picture = {
  format: string;
  /** 0 when the site doesn't say it. */
  height: number;
  fps: number;
  codec: "h264" | "h265" | "av1" | "vp9" | "other";
  hdr: boolean;
  ext: string;
  bytes: number | null;
  /** The file has its own sound, so nothing else has to be joined to it. */
  hasSound: boolean;
};

export type Sound = {
  format: string;
  /** A code like "en" or "es-419". */
  language: string | null;
  original: boolean;
  codec: "aac" | "opus" | "mp3" | "ac3" | "other";
  kbps: number | null;
  channels: number | null;
  ext: string;
  bytes: number | null;
};

export type Subtitle = { language: string; name: string; automatic: boolean };

export type Chapter = { title: string; from: number; to: number };

/** Small frames of the whole video, in sheets, that some sites give before the download. */
export type Strip = { width: number; height: number; columns: number; rows: number; every: number; sheets: string[] };

/** Without pictures and sounds it is one that nobody has read yet, like the videos of a list. */
export type Probe = {
  url: string;
  /** Its place in the page, from 1, when a page has several videos without an address of their own. */
  item: number | null;
  id: string;
  site: string;
  title: string;
  author: string | null;
  /** The address of the channel. */
  home: string | null;
  duration: number | null;
  thumbnail: string | null;
  /** YYYY-MM-DD */
  published: string | null;
  live: "no" | "now" | "upcoming";
  pictures: Picture[];
  sounds: Sound[];
  subtitles: Subtitle[];
  chapters: Chapter[];
  strip: Strip | null;
  /** How many photos the page has, when it has those and no video. */
  photos: number | null;
  /** The page where the app found this video. */
  from: string | null;
};

/** A video that a page loads, and the page. */
export type Found = { url: string; page: string; title: string };

/** One video of a list, with the little that the list says about it. */
export type Entry = {
  url: string;
  item: number | null;
  id: string;
  title: string;
  author: string | null;
  duration: number | null;
  thumbnail: string | null;
  published: string | null;
  kind: "video" | "short" | "live";
  /** Only for members, private or deleted. */
  closed: boolean;
  /** You have downloaded it before. */
  had: boolean;
};

export type List = {
  kind: "channel" | "list" | "search" | "page" | "links";
  url: string;
  title: string;
  entries: Entry[];
  /** The list goes on, and the app only read its start. */
  more: boolean;
};

export type Clip = { from: number; to: number };

export type SoundFormat = "original" | "mp3" | "m4a" | "opus" | "flac" | "wav";
export type Tags = { title: string; artist: string; album: string; year: string; genre: string };
export type Target = "none" | "anywhere" | "editing" | "chat" | "gif";
export type Shape = "original" | "square" | "vertical";
export type Extra = "description" | "comments" | "chat" | "cover" | "info" | "transcript" | "lyrics" | "nfo";
export type Place = "inside" | "beside" | "burned";

export type Choice = {
  take: "video" | "sound" | "both" | "extras";
  /** The tallest picture to take. Null takes the best there is. */
  height: number | null;
  /** What to prefer when a height comes in several codecs. */
  prefer: "compatible" | "quality" | "small";
  /** One exact format from the full list. It wins over `height` and `prefer`. */
  format: string | null;
  container: "auto" | "mp4" | "mkv" | "webm";
  soundFormat: SoundFormat;
  /** Empty takes the original language. */
  languages: string[];
  subtitles: { languages: string[]; place: Place } | null;
  /** Empty takes the whole video. */
  clips: Clip[];
  /** Cuts on the exact frame, which means encoding again around the cut. */
  exact: boolean;
  folder: string;
  sort: "none" | "author" | "site" | "kind" | "list";
  /** Null keeps the title. */
  name: string | null;
  date: "downloaded" | "published";

  /** How to build the name, like "{author} - {title}". A name that you write wins over it. */
  template: string | null;
  noEmoji: boolean;
  /** Puts the place in the list before the name. */
  number: boolean;
  /** What you leave empty keeps what the site says. */
  tags: Tags;
  squareCover: boolean;
  /** One file for each chapter. */
  split: boolean;
  /** All the clips in one file. */
  join: boolean;
  /** Kinds of SponsorBlock to turn into chapters, and kinds to cut out. */
  mark: string[];
  cut: string[];
  /** Where the video goes afterwards, which decides how to convert it. */
  target: Target;
  shape: Shape;
  /** The same volume for every file. */
  even: boolean;
  noSilence: boolean;
  tempo: number;
  extras: Extra[];
  /** A live video from its start instead of from now. */
  fromStart: boolean;
  /** Leaves nothing in the library or in the log. */
  private: boolean;
  after: "nothing" | "open" | "reveal";
  /** A program to run with the path of the file. */
  script: string | null;
  watched: boolean;
  /** Your own options for yt-dlp. */
  args: string[];
  recipe: string | null;
};

/** A choice with a name, to use it again. It only keeps what differs from the usual. */
export type Recipe = {
  id: string;
  name: string;
  choice: Partial<Choice>;
  /** Where it applies by itself: "youtube.com", "youtube.com/@Blender". */
  sites: string[];
};

export type Quality = { height: number; fps: number; hdr: boolean; bytes: number | null };

/** What a choice turns into. */
export type Plan = {
  /** The ending of the file that you get, after converting it. */
  out: string;
  bytes: number | null;
  picture: Picture | null;
  sounds: Sound[];
  ext: string;
  /** Each height the link has, with the size it would take with this choice. */
  qualities: Quality[];
  /** The file types this link can give without converting anything. */
  containers: Choice["container"][];
  /** The yt-dlp command, one argument per item. */
  command: string[];
};

export type Ready = {
  probe: Probe;
  choice: Choice;
  plan: Plan;
  /** The videos, when the link is a list. The probe is then the one of the list itself. */
  list: List | null;
  /** The file, when you already have this video. */
  had: string | null;
  /** The list that this video belongs to, when the link says it. */
  whole: string | null;
};

export type TroubleKind =
  | "login"
  | "bot"
  | "private"
  | "members"
  | "age"
  | "region"
  | "gone"
  | "protected"
  | "upcoming"
  | "password"
  | "photos"
  | "slow-down"
  | "blocked"
  | "space"
  | "offline"
  | "folder"
  | "cookies"
  | "unsupported"
  | "format"
  | "engine"
  | "unknown";

export type Trouble = {
  kind: TroubleKind;
  /** What yt-dlp said. */
  detail: string;
};

/** The place of a download in the list it came from. */
export type InList = { title: string; place: number; count: number };

export type Job = {
  id: string;
  probe: Pick<Probe, "url" | "site" | "title" | "author" | "duration" | "thumbnail" | "strip">;
  choice: Choice;
  state: "waiting" | "running" | "paused" | "failed" | "done";
  step: "reading" | "starting" | "picture" | "sound" | "joining" | "converting" | "moving";
  bytes: number;
  total: number | null;
  /** Bytes per second. */
  speed: number | null;
  /** Seconds left. */
  left: number | null;
  trouble: Trouble | null;
  /** Seconds since 1970 when it tries again by itself. */
  retryAt: number | null;
  files: string[];
  /** How much of a conversion is done, from 0 to 1. */
  part: number | null;
  list: InList | null;
  /** It waits until this moment, in seconds since 1970. */
  startAt: number | null;
  /** The channel or list that brought it, when you follow one. */
  follow: string | null;
};

/** What a start can say about when a download goes. */
export type Origin = { startAt?: number; paused?: boolean; /** The channel or list that you follow, when it comes from one. */ follow?: string };

/** One of the videos that you chose in a list. */
export type Picked = { entry: Entry; place: number; own: Partial<Choice> };

export type Rules = {
  noShorts: boolean;
  noLives: boolean;
  noMembers: boolean;
  /** Words that the title must have (one of them), and words that it can't have. Separated by commas. */
  with: string;
  without: string;
  /** YYYY-MM-DD */
  from: string | null;
  /** Seconds. */
  shortest: number | null;
  longest: number | null;
  perDay: number | null;
};

/** A channel or a list that the app looks at by itself. */
export type Follow = {
  id: string;
  kind: List["kind"];
  url: string;
  title: string;
  thumbnail: string | null;
  choice: Choice;
  rules: Rules;
  /** How much to keep. Null keeps it all. */
  keep: { count: number | null; days: number | null };
  paused: boolean;
  /** Doesn't tell you when one of its downloads finishes. */
  quiet: boolean;
  begun: boolean;
  /** Seconds since 1970 of the last look. */
  checked: number;
  today: number;
  counted: string;
  trouble: Trouble | null;
};

export type Item = {
  id: string;
  url: string;
  site: string;
  title: string;
  author: string | null;
  duration: number | null;
  thumbnail: string | null;
  kind: "video" | "sound" | "other";
  /** Like "1080p" or "MP3". */
  quality: string;
  path: string;
  /** The main file and the ones that came with it, like subtitles. */
  files: string[];
  bytes: number;
  /** Seconds since 1970. */
  finished: number;
  /** The file isn't where it was saved. */
  missing: boolean;
  /** The same for two downloads of the same video. */
  key: string;
  follow: string | null;
  published: string | null;
  /** The cleaning of a channel leaves it alone. */
  protected: boolean;
  /** The site doesn't have it any more. */
  gone: boolean;
};

/** A line of a transcript, in seconds. */
export type Line = { from: number; to: number; words: string };

export type Notice = {
  kind: "telegram" | "discord" | "ntfy" | "webhook";
  /** The address, or the token of a Telegram bot. */
  to: string;
  /** The chat of Telegram. */
  chat: string;
  /** One message for a whole list, instead of one for each video. */
  grouped: boolean;
};

export type Settings = {
  folder: string;
  height: number | null;
  prefer: Choice["prefer"];
  sort: Choice["sort"];
  date: Choice["date"];
  /** Downloads at the same time. */
  parallel: number;
  /** Bytes per second. Null is no limit. */
  limit: number | null;
  /** Seconds to wait between downloads. */
  pause: number;
  lowPriority: boolean;
  offerClipboard: boolean;
  notify: boolean;
  browser: "none" | "safari" | "chrome" | "firefox" | "brave" | "edge";
  cookiesFile: string | null;
  channel: "stable" | "nightly";
  ownYtdlp: string | null;
  ownFfmpeg: string | null;
  theme: "system" | "light" | "dark";
  text: "small" | "normal" | "large";
  compact: boolean;

  recipes: Recipe[];
  /** Starts a link as soon as you paste it. */
  quick: boolean;
  template: string | null;
  noEmoji: boolean;
  proxy: string | null;
  proxyUse: "always" | "blocked";
  /** The sites that go through the proxy. Empty means all. */
  proxySites: string[];
  ip: "any" | "v4" | "v6";
  netrc: boolean;
  /** The passwords are in the Keychain. */
  accounts: { site: string; user: string }[];
  plugins: string | null;
  /** Hours of the day when it can download, like 1 and 7. */
  hours: [number, number] | null;
  /** Hours between one look at what you follow and the next. */
  followEvery: number;
  notices: Notice[];
  /** Where it leaves a copy of the settings each time they change. */
  backup: string | null;
  language: "system" | "en" | "es";
  menuBar: boolean;
  dock: boolean;
  /** Keeps the computer awake while it downloads. */
  awake: boolean;
  atLogin: boolean;
  remote: { on: boolean; network: boolean; port: number; key: string };
};

export type Engine = {
  state: "ready" | "installing" | "checking" | "failed";
  /** From 0 to 1 while it installs. */
  progress: number | null;
  ytdlp: string | null;
  deno: string | null;
  ffmpeg: string | null;
  /** The version you can go back to. */
  previous: string | null;
  /** The program for pages with photos, when you have it. */
  gallery: string | null;
  /** This ffmpeg can draw subtitles on the picture. */
  burns: boolean;
  trouble: Trouble | null;
};
