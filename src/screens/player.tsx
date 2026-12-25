import { ExternalLink, Search, X } from "lucide-react";
import { useDeferredValue, useEffect, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Item, Line } from "@/core/types";
import { clock } from "@/lib/format";
import { search } from "@/lib/search";
import { cn } from "@/lib/utils";
import { play, useApp } from "@/state";
import { t } from "@/text/text";

/** Plays a file from the library in a dialog. Escape or Space closes it. */
export function Player() {
  const item = useApp((state) => state.library.find((one) => one.id === state.playing));
  return item ? <Playing key={item.id} item={item} /> : null;
}

function Playing({ item }: { item: Item }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const [source, setSource] = useState<string | null>(null);
  const [broken, setBroken] = useState(false);
  const [lines, setLines] = useState<Line[]>([]);
  const [now, setNow] = useState(0);

  useEffect(() => dialog.current?.showModal(), []);
  useEffect(() => {
    let here = true;
    void core.play(item.path).then((address) => here && setSource(address));
    void core.transcript(item.id).then((found) => here && setLines(found));
    return () => {
      here = false;
    };
  }, [item]);

  function outside() {
    void core.open(item.path);
    play(null);
  }

  // It doesn't wait for `onClose`, which comes later and could close another player that you had just opened.
  function close() {
    dialog.current?.close();
    play(null);
  }

  return (
    <dialog
      ref={dialog}
      aria-label={t.player.play(item.title)}
      onClose={() => play(null)}
      // A click outside the panel lands on the dialog itself.
      onClick={(event) => event.target === event.currentTarget && close()}
      onKeyDown={(event) => {
        if (event.key !== " " || (event.target as Element).closest("input, button, video")) return;
        event.preventDefault();
        close();
      }}
      className="m-auto w-[min(72rem,calc(100vw-4rem))] overflow-hidden rounded-xl border bg-popover text-popover-foreground shadow-2xl outline-none backdrop:bg-black/40"
    >
      <header className="flex h-12 items-center gap-1 pr-2 pl-4">
        <h2 className="min-w-0 flex-1 truncate font-medium">{item.title}</h2>
        <Tooltip text={t.player.outside} side="bottom">
          <Button variant="ghost" size="icon" onClick={outside} className="size-8 text-muted-foreground">
            <ExternalLink />
          </Button>
        </Tooltip>
        <Tooltip text={t.player.close} shortcut="Esc" side="bottom">
          <Button variant="ghost" size="icon" onClick={close} className="size-8 text-muted-foreground">
            <X />
          </Button>
        </Tooltip>
      </header>
      <div className="flex max-h-[calc(100vh-9rem)] min-h-0 flex-col sm:flex-row">
        <div className="grid min-w-0 shrink-0 place-items-center bg-black sm:flex-1">
          {broken ? (
            <div className="flex aspect-video w-full flex-col items-center justify-center gap-3 text-white">
              <p>{t.player.cant}</p>
              <Button variant="outline" onClick={outside} className="text-foreground">
                {t.player.outside}
              </Button>
            </div>
          ) : (
            source && (
              // The system's controls include AirPlay, full screen and picture in picture.
              <video
                ref={video}
                src={source}
                controls
                autoPlay
                playsInline
                poster={item.thumbnail ?? undefined}
                {...{ "x-webkit-airplay": "allow" }}
                onError={() => setBroken(true)}
                onTimeUpdate={(event) => setNow(event.currentTarget.currentTime)}
                className={cn("max-h-[calc(100vh-9rem)] w-full", item.kind === "sound" && "aspect-video")}
              />
            )
          )}
        </div>
        {lines.length > 0 && (
          <Transcript
            lines={lines}
            now={now}
            onGo={(time) => {
              if (!video.current) return;
              video.current.currentTime = time;
              void video.current.play();
            }}
          />
        )}
      </div>
    </dialog>
  );
}

function Transcript({ lines, now, onGo }: { lines: Line[]; now: number; onGo: (time: number) => void }) {
  const [query, setQuery] = useState("");
  const found = search(lines, useDeferredValue(query), ({ words }) => words);
  const current = lines.findLast((line) => line.from <= now);
  const list = useRef<HTMLUListElement>(null);

  // The transcript scrolls with the video, except while you search.
  useEffect(() => {
    if (!query) list.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "center" });
  }, [current, query]);

  return (
    <aside aria-label={t.player.transcript} className="flex min-h-0 flex-col max-sm:flex-1 sm:w-80 sm:shrink-0 sm:border-l">
      <div className="p-3">
        <Input type="search" aria-label={t.player.find} placeholder={t.player.find} value={query} onChange={(event) => setQuery(event.target.value)} start={<Search />} className="h-8" />
      </div>
      <ul ref={list} className="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
        {found.map((line, i) => (
          <li key={i}>
            <button
              type="button"
              aria-current={line === current || undefined}
              onClick={() => onGo(line.from)}
              className="flex w-full cursor-pointer gap-2.5 rounded-lg px-2 py-1.5 text-left outline-none hover:bg-accent focus-visible:ring-3 focus-visible:ring-ring/50 aria-[current]:bg-accent"
            >
              <span className="w-10 shrink-0 text-[0.8125rem] leading-5.5 text-muted-foreground tabular-nums">{clock(line.from)}</span>
              <span className="min-w-0 flex-1">{line.words}</span>
            </button>
          </li>
        ))}
        {!found.length && <li className="px-2 py-1.5 text-muted-foreground">{t.player.none}</li>}
      </ul>
    </aside>
  );
}
