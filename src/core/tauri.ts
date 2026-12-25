import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readText } from "@tauri-apps/plugin-clipboard-manager";
import { open as pick } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, type Way } from "@/core/api";
import type { Screen } from "@/core/core";

/** What can take a while. The rest is answered in the order you ask for it. */
const slow = new Set(["read", "search", "find_tags", "remove", "trash", "bring", "test_notice", "update_engine", "previous_engine"]);

const ask: Way["ask"] = (name, args = {}) => invoke(slow.has(name) ? "ask_slow" : "ask", { name, args });

/** Asks for a value and then listens to its changes. */
const hear: Way["hear"] =
  <T>(topic: string) =>
  (tell: (value: T) => void) => {
    let on = true;
    let fresh = false;
    const stop = listen<T>(topic, ({ payload }) => {
      fresh = true;
      if (on) tell(payload);
    });
    // What arrives while the first answer is on its way is newer than that answer.
    void stop.then(() => ask<T>(`get_${topic}`)).then((value) => on && !fresh && tell(value));
    return () => {
      on = false;
      void stop.then((run) => run());
    };
  };

/** Listens to something that only happens now and then, and has no value to ask for. */
const on =
  <T>(topic: string) =>
  (tell: (value: T) => void) => {
    const stop = listen<T>(topic, ({ payload }) => tell(payload));
    return () => void stop.then((run) => run());
  };

const clipboard = () => readText().catch(() => null);

export const tauri = () =>
  api(
    {
      ask,
      hear,
      pickText: () => invoke("pick_text"),
      saveText: (name, text) => invoke("save_text", { name, text }),
      // The covers are files, and the window reads files through an address of its own.
      cover: ({ thumbnail }) => thumbnail && convertFileSrc(thumbnail),
    },
    {
      local: true,
      play: (path) => invoke("play", { path }).then(() => convertFileSrc(path)),
      open: (path) => invoke("open_file", { path }),
      reveal: (path) => invoke("reveal", { path }),
      openLink: (url) => openUrl(url),
      remoteAddress: () => invoke("remote_address"),
      feedAddress: (id) => ask("feed_address", { id }),
      pickFolder: () => pick({ directory: true }),
      pickFile: () => pick(),
      clipboard,
      openFinder: (url) => invoke("open_finder", { url }),
      closeFinder: () => invoke("close_finder"),
      onFound: on("found"),
      onGo: on<Screen>("go"),
      onAdded(tell) {
        const take = () => void invoke<string[]>("take_added").then((links) => links.length && tell(links));
        const added = listen("added", take);
        const paste = listen("paste", () => void clipboard().then((text) => text && tell([text])));
        // The link that opened the app was there before the window.
        void added.then(take);
        return () => [added, paste].forEach((stop) => void stop.then((run) => run()));
      },
    },
  );
