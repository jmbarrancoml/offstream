import type { Core } from "@/core/core";
import type { Item, Ready } from "@/core/types";
import { t } from "@/text/text";

/** How the window talks to the core: through Tauri in the app, and over HTTP in a browser. */
export type Way = {
  /** Calls a function in `src-tauri/core/src/api.rs` by its name. */
  ask<T>(name: string, args?: Record<string, unknown>): Promise<T>;
  /** Calls `tell` with the value of a topic, now and each time it changes. */
  hear<T>(topic: string): (tell: (value: T) => void) => () => void;
  /** Asks you for a text file. Null if you cancel. */
  pickText(): Promise<string | null>;
  saveText(name: string, text: string): Promise<void>;
  /** The address of an item's cover. */
  cover(item: Item): string | null;
};

/** The calls that the app and a browser do in different ways. */
type Local = Pick<Core, "local" | "play" | "open" | "reveal" | "openLink" | "remoteAddress" | "feedAddress" | "pickFolder" | "pickFile" | "clipboard" | "onGo" | "onAdded" | "openFinder" | "closeFinder" | "onFound">;

export function api({ ask, hear, pickText, saveText, cover }: Way, local: Local): Core {
  const call =
    <T>(name: string, ...keys: string[]) =>
    (...values: unknown[]) =>
      ask<T>(name, Object.fromEntries(keys.map((key, i) => [key, values[i]])));

  /** Asks you for a file and sends its text to the core. */
  const withFile = async <T>(use: (text: string) => Promise<T>) => {
    const text = await pickText();
    return text === null ? null : use(text);
  };

  return {
    ...local,
    saveText,

    read: (url, all = false) => ask("read", { url, all }),
    search: call("search", "words"),
    readText: call("read_text", "text"),
    readFile: () =>
      withFile(async (text) => {
        const ready = await ask<Ready | null>("read_text", { text });
        if (!ready) throw new Error(t.field.fileEmpty);
        return ready;
      }),
    plan: call("plan", "probe", "choice"),
    withRecipe: call("with_recipe", "probe", "id"),
    findTags: call("find_tags", "title", "artist"),
    unlock: call("unlock", "url", "password"),

    start: call("start", "probe", "choice", "origin"),
    startList: call("start_list", "title", "site", "count", "picked", "choice", "origin"),
    schedule: call("schedule", "id", "at"),
    pause: call("pause", "id"),
    resume: call("resume", "id"),
    retry: call("retry", "id", "patch"),
    remove: call("remove", "id"),
    move: call("move_job", "id", "before"),
    pauseAll: call("pause_all"),
    resumeAll: call("resume_all"),
    retryFailed: call("retry_failed"),
    clearDone: call("clear_done"),
    sleepAtTheEnd: call("sleep_at_the_end", "on"),
    goPrivate: call("go_private", "on"),
    cameFrom: (found) => ask("came_from", { ...found }),
    onJobs: hear("jobs"),

    onLibrary: (tell) => hear<Item[]>("library")((items) => tell(items.map((item) => ({ ...item, thumbnail: cover(item) })))),
    trash: call("trash", "id"),
    rename: call("rename", "id", "name"),
    protect: call("protect", "id", "on"),
    bring: call("bring", "folder"),
    checkOriginals: call("check_originals"),
    transcript: call("transcript", "id"),

    onFollows: hear("follows"),
    follow: call("follow", "kind", "url", "title", "choice"),
    saveFollow: call("save_follow", "follow"),
    unfollow: call("unfollow", "id"),
    checkFollows: call("check_follows", "id"),
    followFile: () => withFile((text) => ask<number>("follow_text", { text })),

    onSettings: hear("settings"),
    save: call("save_settings", "settings"),
    savePassword: call("save_password", "site", "password"),
    exportSettings: async () => saveText("offstream-settings.json", await ask("settings_text")),
    importSettings: async () => void (await withFile((text) => ask("import_settings", { text }))),
    resetSettings: call("reset_settings"),
    testNotice: call("test_notice", "notice"),
    onEngine: hear("engine"),
    updateEngine: call("update_engine"),
    previousEngine: call("previous_engine"),
    exportLog: async () => saveText("log.txt", await ask("log_text")),
    space: call("space", "folder"),
  };
}
