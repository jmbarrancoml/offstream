import { api, type Way } from "@/core/api";
import type { Item } from "@/core/types";

// The window in a browser: on a phone, or in front of a server. `src-tauri/core/src/door.rs` answers it.

const KEY = "key";

/** The key comes after the "#" of the address the first time, and then this browser keeps it. */
export function findKey(): string | null {
  const given = new URLSearchParams(location.hash.slice(1)).get("key");
  if (given) {
    localStorage.setItem(KEY, given);
    // Out of the address, so nobody copies it by accident.
    history.replaceState(null, "", location.pathname);
  }
  return given ?? localStorage.getItem(KEY);
}

/** Keeps a key that you wrote, or a whole address with its key. */
export function saveKey(text: string) {
  localStorage.setItem(KEY, text.split("key=").pop()!.trim());
  location.reload();
}

type News = { at: number } & Record<string, unknown>;

export function web(key: string) {
  const headers = { Authorization: `Bearer ${key}` };
  /** The key that players use. It opens files and nothing else. */
  let files = "";

  async function send(path: string, init?: RequestInit) {
    const answer = await fetch(path, { ...init, headers });
    if (answer.status === 401) {
      localStorage.removeItem(KEY);
      location.reload();
    }
    const value: unknown = await answer.json();
    if (!answer.ok) throw value;
    return value;
  }

  const ask: Way["ask"] = <T>(name: string, args = {}) => send(`/api/${name}`, { method: "POST", body: JSON.stringify(args) }) as Promise<T>;

  const last: Record<string, unknown> = {};
  const ears = new Map<string, Set<(value: never) => void>>();

  /** Asks what is new, again and again. The answer waits on the other side until there is something. */
  async function listenForever() {
    for (let at = 0; ; ) {
      try {
        files ||= await ask<string>("files_key");
        const news = (await send(`/api/changes?since=${at}`)) as News;
        at = news.at;
        for (const [topic, value] of Object.entries(news)) {
          last[topic] = value;
          ears.get(topic)?.forEach((tell) => tell(value as never));
        }
      } catch {
        // The computer sleeps or the network went away. It asks for everything again when they come back.
        at = 0;
        await new Promise((resolve) => setTimeout(resolve, 2000));
      }
    }
  }
  void listenForever();

  const idOf = (path: string) => (last.library as Item[] | undefined)?.find((item) => item.path === path)?.id;
  const ending = (path: string) => path.slice(path.lastIndexOf(".") + 1);
  /** Players look at the ending of an address to know what comes. */
  const file = (path: string) => {
    const id = idOf(path);
    if (!id) throw new Error("The file isn't in the library");
    return `/file/${id}.${ending(path)}?key=${files}`;
  };

  function download(address: string, name: string) {
    const link = document.createElement("a");
    link.href = address;
    link.download = name;
    link.click();
  }

  return api(
    {
      ask,
      hear: (topic) => (tell) => {
        const mine = ears.get(topic) ?? new Set();
        ears.set(topic, mine.add(tell as (value: never) => void));
        if (topic in last) tell(last[topic] as never);
        return () => void mine.delete(tell as (value: never) => void);
      },
      pickText: () =>
        new Promise((resolve) => {
          const field = document.createElement("input");
          field.type = "file";
          field.onchange = () => void field.files?.[0]?.text().then(resolve);
          field.oncancel = () => resolve(null);
          field.click();
        }),
      async saveText(name, text) {
        const address = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
        download(address, name);
        URL.revokeObjectURL(address);
      },
      cover: ({ id, thumbnail }) => thumbnail && `/cover/${id}.jpg?key=${files}`,
    },
    {
      local: false,
      play: async (path) => file(path),
      open: async (path) => void window.open(file(path), "_blank", "noopener"),
      reveal: async (path) => download(file(path), path.slice(path.lastIndexOf("/") + 1)),
      openLink: async (url) => void window.open(url, "_blank", "noopener"),
      remoteAddress: async () => null,
      feedAddress: async (id) => `${location.origin}/feed/${id}.xml?key=${files}`,
      pickFolder: async () => null,
      pickFile: async () => null,
      clipboard: () => navigator.clipboard?.readText().catch(() => null) ?? Promise.resolve(null),
      onGo: () => () => {},
      onAdded: () => () => {},
      // A page can't look inside another one. Only the app on the computer can.
      openFinder: async () => {},
      closeFinder: async () => {},
      onFound: () => () => {},
    },
  );
}
