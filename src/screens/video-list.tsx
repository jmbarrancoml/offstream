import { ChevronsUpDown, Download } from "lucide-react";
import { useRef } from "react";
import { Thumb } from "@/components/thumb";
import { Button } from "@/components/ui/button";
import { Menu, MenuItem } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Choice, Entry, List } from "@/core/types";
import { markAll, markOwn, pickedOf, read, type Draft, type Mark } from "@/state";
import { t } from "@/text/text";

/** The videos of a list. You can choose which ones to download, and the quality of each one. */
export function VideoList({ draft, list }: { draft: Draft; list: List }) {
  const { id, marks, reversed } = draft;
  const last = useRef(0);
  const order = list.entries.map((_, at) => at);
  if (reversed) order.reverse();

  function press(at: number, shift: boolean) {
    const on = !marks[at].on;
    // Shift changes all the videos between this one and the last one you clicked.
    const [from, to] = shift ? [Math.min(at, last.current), Math.max(at, last.current)] : [at, at];
    markAll(id, (place) => (place >= from && place <= to ? on : marks[place].on));
    last.current = at;
  }

  return (
    <div className="flex flex-col gap-2">
      <ul aria-label={t.which.label} className="max-h-96 divide-y overflow-y-auto rounded-lg border">
        {order.map((at) => (
          <li key={at} className="[contain-intrinsic-size:auto_3.25rem] [content-visibility:auto]">
            <Row entry={list.entries[at]} mark={marks[at]} place={reversed ? list.entries.length - at : at + 1} onPress={(shift) => press(at, shift)} onOwn={(own) => markOwn(id, at, own)} />
          </li>
        ))}
      </ul>
      <div className="flex items-center gap-2 text-[0.8125rem] text-muted-foreground">
        <p className="flex-1">
          {list.more ? t.list.more(list.entries.length) : t.list.shift}
          {list.more && (
            <Button variant="ghost" size="sm" onClick={() => void read(id, true)} className="ml-1">
              {t.list.readAll}
            </Button>
          )}
        </p>
        <Tooltip text={t.list.save}>
          <Button
            variant="ghost"
            size="icon"
            onClick={() => {
              const links = pickedOf(draft).map(({ entry }) => entry.url);
              void core.saveText(`${list.title || t.nav.downloads}.txt`, `${(links.length ? links : list.entries.map(({ url }) => url)).join("\n")}\n`);
            }}
            className="size-8"
          >
            <Download />
          </Button>
        </Tooltip>
      </div>
    </div>
  );
}

const heights: Choice["height"][] = [2160, 1080, 720, 480];

type RowProps = { entry: Entry; mark: Mark; place: number; onPress: (shift: boolean) => void; onOwn: (own: Partial<Choice>) => void };

function Row({ entry, mark, place, onPress, onOwn }: RowProps) {
  const facts = [entry.author, entry.kind !== "video" && t.list[entry.kind], entry.had && t.list.had, entry.closed && t.list.closed].filter(Boolean).join(" · ");
  const own = mark.own.take === "sound" ? t.take.manyItem.sound : mark.own.height ? `${mark.own.height}p` : null;
  return (
    <div className="flex items-center gap-3 pr-2 pl-3 hover:bg-accent/60">
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 py-1.5 has-disabled:cursor-default has-disabled:opacity-50">
        <input
          type="checkbox"
          checked={mark.on}
          disabled={entry.closed}
          // The change event doesn't say if Shift is down.
          onChange={() => {}}
          onClick={(event) => onPress(event.shiftKey)}
          className="size-4 shrink-0 accent-(--primary) outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
        />
        <span className="w-6 shrink-0 text-right text-[0.8125rem] text-muted-foreground tabular-nums">{place}</span>
        <Thumb of={entry} className="w-16" />
        <span className="min-w-0 flex-1">
          <span className="block truncate" title={entry.title}>
            {entry.title}
          </span>
          {facts && <span className="block truncate text-[0.8125rem] text-muted-foreground">{facts}</span>}
        </span>
      </label>
      {!entry.closed && (
        <Menu
          align="end"
          label={t.list.own(entry.title)}
          trigger={
            <Button variant="ghost" size="sm" aria-label={t.list.own(entry.title)} className="text-muted-foreground tabular-nums">
              {own}
              <ChevronsUpDown />
            </Button>
          }
        >
          <MenuItem selected={!own} onSelect={() => onOwn({})}>
            {t.list.same}
          </MenuItem>
          {heights.map((height) => (
            <MenuItem key={height} selected={mark.own.height === height} onSelect={() => onOwn({ take: "video", height })}>
              {`${height}p`}
            </MenuItem>
          ))}
          <MenuItem selected={mark.own.take === "sound"} onSelect={() => onOwn({ take: "sound" })}>
            {t.take.manyItem.sound}
          </MenuItem>
        </Menu>
      )}
    </div>
  );
}
