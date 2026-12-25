import { ArrowDownToLine, FolderClosed, Rss, Settings2 } from "lucide-react";
import { useEffect, useState } from "react";
import { TroubleNote } from "@/components/trouble-note";
import { CommandMenu, type Command } from "@/components/ui/command-menu";
import { Progress } from "@/components/ui/progress";
import { Toaster, toast } from "@/components/ui/toast";
import { core } from "@/core/core";
import type { Job, Trouble } from "@/core/types";
import { cn } from "@/lib/utils";
import { Downloads } from "@/screens/downloads";
import { Following } from "@/screens/following";
import { Library } from "@/screens/library";
import { SettingsScreen } from "@/screens/settings";
import { settingRows } from "@/screens/settings-rows";
import { addLinks, addReady, connect, go, goPrivate, openOptions, sleepAtTheEnd, useApp, type Screen, type State, type Tab } from "@/state";
import { t } from "@/text/text";

const screens: Record<Screen, () => React.ReactNode> = { downloads: Downloads, library: Library, following: Following, settings: SettingsScreen };

export function App() {
  const screen = useApp((state) => state.screen);
  const Now = screens[screen];
  useEffect(connect, []);
  useLook();
  useLinksFromAnywhere();
  useFailures();

  return (
    <div className="flex h-dvh flex-col-reverse sm:flex-row">
      <Sidebar />
      <main className="flex min-h-0 min-w-0 flex-1 flex-col">
        <h1 className="sr-only">{t.nav[screen]}</h1>
        <Now />
      </main>
      <Commands />
      <Toaster />
    </div>
  );
}

function Sidebar() {
  const active = useApp((state) => state.jobs.filter((job) => job.state === "running" || job.state === "waiting").length);
  return (
    <nav className="flex shrink-0 justify-around border-t bg-side px-2.5 pt-1.5 pb-[max(0.375rem,env(safe-area-inset-bottom))] sm:w-15 sm:flex-col sm:justify-start sm:gap-0.5 sm:border-t-0 sm:border-r sm:pt-0 sm:pb-3 md:w-52">
      <div data-tauri-drag-region className="hidden h-16 shrink-0 sm:block" />
      <Go to="downloads" icon={<ArrowDownToLine />} note={active || undefined} />
      <Go to="library" icon={<FolderClosed />} />
      <Go to="following" icon={<Rss />} />
      <div data-tauri-drag-region className="hidden flex-1 sm:block" />
      <EngineNote />
      <Go to="settings" icon={<Settings2 />} />
    </nav>
  );
}

function Go({ to, icon, note }: { to: Screen; icon: React.ReactNode; note?: number }) {
  const here = useApp((state) => state.screen === to);
  return (
    <button
      type="button"
      aria-current={here ? "page" : undefined}
      onClick={() => go(to)}
      className={cn(
        "flex h-11 min-w-14 cursor-pointer items-center justify-center gap-2.5 rounded-lg px-2.5 sm:h-8.5 sm:min-w-0 font-medium text-muted-foreground outline-none hover:bg-foreground/5 hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 md:justify-start [&_svg]:size-4 [&_svg]:shrink-0",
        here && "bg-foreground/8 text-foreground hover:bg-foreground/8",
      )}
    >
      {icon}
      <span className="sr-only md:not-sr-only md:flex-1 md:text-left">{t.nav[to]}</span>
      {note !== undefined && <span className="hidden text-[0.8125rem] tabular-nums md:block">{note}</span>}
    </button>
  );
}

/** Shows while the app installs yt-dlp, or when it couldn't install it. */
function EngineNote() {
  const engine = useApp((state) => state.engine);
  if (engine?.state === "installing")
    return (
      <div className="mb-2 hidden px-1.5 text-[0.8125rem] md:block">
        <Progress label={t.engine.installing} value={engine.progress === null ? undefined : engine.progress * 100} />
        <p className="mt-1.5 leading-snug text-muted-foreground">{t.engine.installingText}</p>
      </div>
    );
  if (engine?.state === "failed" && engine.trouble)
    return (
      <div className="mb-2 hidden px-1.5 text-[0.8125rem] md:block">
        {/* For an "engine" error, the button already installs yt-dlp again. */}
        <TroubleNote trouble={engine.trouble} onRetry={() => engine.trouble?.kind !== "engine" && core.updateEngine()} />
      </div>
    );
  return null;
}

/** The options that you can find with ⌘K, also by their name in yt-dlp. */
const optionCommands: { tab: Tab; label: string; flags: string }[] = [
  { tab: "picture", label: t.quality.label, flags: "--format -f resolution 4K HDR codec --format-sort" },
  { tab: "picture", label: t.details.container, flags: "--merge-output-format --remux-video mp4 mkv" },
  { tab: "picture", label: t.details.target, flags: "--recode-video convert premiere prores whatsapp gif gpu" },
  { tab: "picture", label: t.details.shape, flags: "crop square vertical aspect" },
  { tab: "sound", label: t.details.languages, flags: "--audio-multistreams dub original audio track" },
  { tab: "sound", label: t.soundFormat.label, flags: "--extract-audio -x --audio-format mp3 flac opus" },
  { tab: "sound", label: t.details.tags, flags: "--embed-metadata --parse-metadata artist album musicbrainz id3" },
  { tab: "sound", label: t.details.squareCover, flags: "--embed-thumbnail --convert-thumbnails artwork" },
  { tab: "sound", label: t.details.even, flags: "loudnorm normalize volume" },
  { tab: "sound", label: t.details.noSilence, flags: "silenceremove" },
  { tab: "sound", label: t.details.tempo, flags: "atempo speed" },
  { tab: "text", label: t.subtitles.label, flags: "--write-subs --write-auto-subs --embed-subs --sub-langs srt captions" },
  { tab: "text", label: t.details.extras, flags: "--write-description --write-comments --write-info-json --write-thumbnail live_chat transcript lyrics nfo plex jellyfin" },
  { tab: "clip", label: t.details.clips, flags: "--download-sections --force-keyframes-at-cuts trim cut" },
  { tab: "clip", label: t.details.split, flags: "--split-chapters --embed-chapters" },
  { tab: "clip", label: t.details.sponsor, flags: "--sponsorblock-mark --sponsorblock-remove skip ads" },
  { tab: "file", label: t.details.name, flags: "--output -o filename rename" },
  { tab: "file", label: t.details.template, flags: "--output -o template" },
  { tab: "file", label: t.details.sort, flags: "--paths -P subfolder" },
  { tab: "file", label: t.details.date, flags: "--mtime modified" },
  { tab: "file", label: t.details.after, flags: "--exec open" },
  { tab: "file", label: t.details.script, flags: "--exec script program" },
  { tab: "file", label: t.details.watched, flags: "--mark-watched" },
  { tab: "file", label: t.details.args, flags: "extractor-args arguments command custom" },
  { tab: "file", label: t.details.copyCommand, flags: "terminal" },
];

function Commands() {
  const [open, setOpen] = useState(false);
  // Downloads change several times a second, so it only builds the list while the menu is open.
  const state = useApp((now) => (open ? now : null));
  return <CommandMenu commands={state ? commandsFor(state) : []} open={open} onOpenChange={setOpen} placeholder={t.commands.placeholder} />;
}

function commandsFor({ settings, engine, jobs, drafts, follows, private: hidden, sleepy }: State): Command[] {
  const { groups } = t.commands;
  const draft = drafts.find((one) => one.probe);
  const has = (state: Job["state"]) => jobs.some((job) => job.state === state);

  return [
    { group: groups.now, label: t.commands.paste, hint: "⌘V", onSelect: () => void core.clipboard().then((text) => text && addLinks(text)) },
    { group: groups.now, label: t.field.file, keywords: "--batch-file txt csv json import", onSelect: () => void core.readFile().then((ready) => ready && addReady(ready)) },
    ...(has("running") ? [{ group: groups.now, label: t.jobs.pauseAll, onSelect: () => void core.pauseAll() }] : []),
    ...(has("paused") ? [{ group: groups.now, label: t.jobs.resumeAll, onSelect: () => void core.resumeAll() }] : []),
    ...(has("failed") ? [{ group: groups.now, label: t.jobs.retryFailed, keywords: "--retries", onSelect: () => void core.retryFailed() }] : []),
    { group: groups.now, label: hidden ? `${t.field.private}: ${t.field.privateOff}` : t.field.private, keywords: "history incognito", onSelect: () => void goPrivate(!hidden) },
    ...(has("running") || has("waiting") ? [{ group: groups.now, label: t.jobs.sleep, keywords: "shutdown", hint: sleepy ? "✓" : undefined, onSelect: () => void sleepAtTheEnd(!sleepy) }] : []),
    ...(follows.length ? [{ group: groups.now, label: t.following.checkOne, keywords: "--download-archive subscriptions", onSelect: () => void core.checkFollows() }] : []),
    { group: groups.now, label: t.following.file, keywords: "opml takeout import", onSelect: () => void core.followFile() },
    ...(draft ? optionCommands.map(({ tab, label, flags }) => ({ group: groups.options, label, keywords: flags, hint: t.details.tabs[tab], onSelect: () => openOptions(draft.id, tab) })) : []),
    ...(Object.keys(screens) as Screen[]).map((to) => ({ group: groups.go, label: t.nav[to], onSelect: () => go(to) })),
    ...(settings
      ? settingRows(settings, engine).map(({ label, hint, flags, section }) => ({
          group: groups.settings,
          label,
          keywords: `${flags ?? ""} ${hint ?? ""}`,
          hint: t.settings.sections[section],
          onSelect: () => go("settings", label),
        }))
      : []),
  ];
}

/** Theme and text size. */
function useLook() {
  const theme = useApp((state) => state.settings?.theme ?? "system");
  const text = useApp((state) => state.settings?.text ?? "normal");
  useEffect(() => {
    document.documentElement.dataset.text = text;
  }, [text]);
  useEffect(() => {
    const system = window.matchMedia("(prefers-color-scheme: dark)");
    const paint = () => document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && system.matches));
    paint();
    system.addEventListener("change", paint);
    return () => system.removeEventListener("change", paint);
  }, [theme]);
}

/** Shows a message when something you asked for fails, like deleting a file on a disk that isn't connected. */
function useFailures() {
  useEffect(() => {
    const tell = ({ reason }: PromiseRejectionEvent) => {
      const { title, text } = typeof reason === "object" && reason?.kind in t.trouble ? { title: t.trouble[(reason as Trouble).kind].title, text: reason.detail } : { title: t.trouble.unknown.title, text: String(reason) };
      toast(title, { text, kind: "error" });
    };
    window.addEventListener("unhandledrejection", tell);
    return () => window.removeEventListener("unhandledrejection", tell);
  }, []);
}

/** Adds the links that you paste or drop on any screen. Text fields keep what you paste, except for links in a search box. */
function useLinksFromAnywhere() {
  useEffect(() => {
    const paste = (event: ClipboardEvent) => {
      // Switches are inputs too, but you can't paste text in them.
      if ((event.target as Element).closest?.("textarea, input:not([type=search], [type=checkbox], [type=radio])")) return;
      if (addLinks(event.clipboardData?.getData("text") ?? "")) event.preventDefault();
    };
    const over = (event: DragEvent) => {
      if (event.dataTransfer?.types.some((type) => type === "text/uri-list" || type === "text/plain")) event.preventDefault();
    };
    const drop = (event: DragEvent) => {
      const text = event.dataTransfer?.getData("text/uri-list") || event.dataTransfer?.getData("text/plain");
      if (!text) return;
      event.preventDefault();
      addLinks(text);
    };
    window.addEventListener("paste", paste);
    window.addEventListener("dragover", over);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("paste", paste);
      window.removeEventListener("dragover", over);
      window.removeEventListener("drop", drop);
    };
  }, []);
}
