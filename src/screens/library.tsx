import { ChevronsUpDown, Ellipsis, FolderOpen, Search, Shield, Trash2 } from "lucide-react";
import { useDeferredValue, useState } from "react";
import { EditableName } from "@/components/editable-name";
import { Thumb } from "@/components/thumb";
import { Toolbar, toolbarField } from "@/components/toolbar";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { Segmented } from "@/components/ui/segmented";
import { toast } from "@/components/ui/toast";
import { Tooltip } from "@/components/ui/tooltip";
import { UndoRow } from "@/components/ui/undo-row";
import { core } from "@/core/core";
import type { Item } from "@/core/types";
import { optionsOf } from "@/details/options";
import { bytes, day } from "@/lib/format";
import { copyText, revealLabel } from "@/lib/here";
import { search } from "@/lib/search";
import { cn } from "@/lib/utils";
import { Player } from "@/screens/player";
import { addLinks, play, useApp } from "@/state";
import { t } from "@/text/text";

type Sort = keyof typeof t.library.sortItem;

const order: Record<Sort, (a: Item, b: Item) => number> = {
  recent: (a, b) => b.finished - a.finished,
  name: (a, b) => a.title.localeCompare(b.title),
  size: (a, b) => b.bytes - a.bytes,
  author: (a, b) => (a.author ?? "").localeCompare(b.author ?? "") || b.finished - a.finished,
  published: (a, b) => (b.published ?? "").localeCompare(a.published ?? ""),
};

export function Library() {
  const items = useApp((state) => state.library);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState<"all" | Item["kind"]>("all");
  const [sort, setSort] = useState<Sort>("recent");
  const [space, setSpace] = useState(false);
  const text = useDeferredValue(query);
  const texts = items.some((item) => item.kind === "other");
  const found = search(
    items.filter((item) => kind === "all" || item.kind === kind).sort(order[sort]),
    text,
    ({ title, author, site }) => `${title} ${author ?? ""} ${site}`,
  );

  async function bring() {
    const folder = await core.pickFolder();
    if (folder) toast(t.library.brought(await core.bring(folder)));
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <Toolbar>
        <Input
          type="search"
          autoFocus
          aria-label={t.library.search}
          placeholder={t.library.search}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          start={<Search />}
          className={toolbarField}
        />
        <Menu
          align="end"
          label={t.library.tools}
          trigger={
            <Button variant="ghost" size="icon" aria-label={t.library.more} className="text-muted-foreground">
              <Ellipsis />
            </Button>
          }
        >
          {core.local && <MenuItem onSelect={() => void bring()}>{t.library.bring}</MenuItem>}
          <MenuItem
            disabled={!items.length}
            onSelect={() => {
              void core.checkOriginals();
              toast(t.library.checking);
            }}
          >
            {t.library.check}
          </MenuItem>
          <MenuSeparator />
          <MenuItem checked={space} onSelect={() => setSpace(!space)}>
            {t.library.space}
          </MenuItem>
        </Menu>
      </Toolbar>
      <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-8">
        <div className="mx-auto max-w-3xl">
          {items.length > 0 && (
            <div className="mb-2 flex h-8 items-center gap-3">
              <Segmented
                size="sm"
                label={t.library.search}
                options={optionsOf({ all: t.library.all, video: t.library.video, sound: t.library.sound, other: t.library.other }).filter(({ value }) => value !== "other" || texts)}
                value={kind}
                onChange={(value) => setKind(value as typeof kind)}
                className="bg-secondary"
              />
              <span className="flex-1 text-[0.8125rem] text-muted-foreground tabular-nums max-sm:hidden">{t.library.total(found.length, bytes(found.reduce((total, item) => total + item.bytes, 0)))}</span>
              <Menu
                align="end"
                label={t.library.sort}
                trigger={
                  <Button variant="ghost" size="sm" className="-mr-1 ml-auto">
                    {t.library.sortItem[sort]}
                    <ChevronsUpDown className="text-muted-foreground" />
                  </Button>
                }
              >
                {(Object.keys(order) as Sort[]).map((one) => (
                  <MenuItem key={one} selected={one === sort} onSelect={() => setSort(one)}>
                    {t.library.sortItem[one]}
                  </MenuItem>
                ))}
              </Menu>
            </div>
          )}
          {space && items.length > 0 && (
            <Space
              items={found}
              onChoose={(author) => {
                setQuery(author);
                setSpace(false);
              }}
            />
          )}
          {found.length > 0 ? (
            <ul className="divide-y overflow-hidden rounded-xl border bg-background shadow-xs">
              {found.map((item) => (
                <li key={item.id} className={cn(found.length > 60 && "[contain-intrinsic-size:auto_4.25rem] [content-visibility:auto]")}>
                  <Row item={item} />
                </li>
              ))}
            </ul>
          ) : (
            <EmptyState className="pt-[18vh]" title={items.length ? t.parts.none(query.trim() || t.library[kind]) : t.library.empty} text={items.length ? undefined : t.library.emptyText} />
          )}
        </div>
      </div>
      <Player />
    </div>
  );
}

/** The disk space of each channel, the largest first. */
function Space({ items, onChoose }: { items: Item[]; onChoose: (author: string) => void }) {
  const sizes = new Map<string, number>();
  for (const { author, bytes: size } of items) sizes.set(author ?? "", (sizes.get(author ?? "") ?? 0) + size);
  const channels = [...sizes].sort((a, b) => b[1] - a[1]).slice(0, 12);
  const largest = channels[0]?.[1] || 1;
  return (
    <ul aria-label={t.library.space} className="mb-4 rounded-xl border bg-background p-1.5 shadow-xs">
      {channels.map(([author, size]) => (
        <li key={author}>
          <button
            type="button"
            disabled={!author}
            onClick={() => onChoose(author)}
            className="grid w-full cursor-pointer grid-cols-[7rem_1fr_4rem] sm:grid-cols-[12rem_1fr_5rem] items-center gap-3 rounded-lg px-2.5 py-1.5 text-left outline-none hover:bg-accent focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-default"
          >
            <span className="truncate">{author || t.library.noAuthor}</span>
            <span className="h-1.5 rounded-full bg-foreground/70" style={{ width: `${Math.max(1, (size / largest) * 100)}%` }} />
            <span className="text-right text-[0.8125rem] text-muted-foreground tabular-nums">{bytes(size)}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Row({ item }: { item: Item }) {
  const compact = useApp((state) => state.settings?.compact);
  const plays = !item.missing && item.kind !== "other";
  const facts = [item.author, item.quality, bytes(item.bytes), day(item.finished), item.gone && t.library.gone];
  return (
    <UndoRow name={item.title} icon={<Trash2 className="size-4" aria-hidden />} onRemove={() => void core.trash(item.id)} className={cn("pr-3 pl-3", compact ? "py-1.5" : "py-3")}>
      <div className="flex items-center gap-3">
        {!compact && (
          <button
            type="button"
            disabled={!plays}
            onClick={() => play(item.id)}
            className="relative cursor-pointer rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-default disabled:opacity-50"
          >
            <span className="sr-only">{t.player.play(item.title)}</span>
            <Thumb of={item} sound={item.kind === "sound"} className="w-20" />
          </button>
        )}
        <div className="min-w-0 flex-1">
          <EditableName value={item.title} label={t.library.rename} onChange={(name) => void core.rename(item.id, name)} />
          <p className="flex items-center gap-1.5 text-[0.8125rem] text-muted-foreground tabular-nums">
            {item.protected && <Shield className="size-3.5 shrink-0" aria-label={t.library.protect} />}
            <span className="truncate">{item.missing ? <span className="text-destructive">{t.library.missing}</span> : facts.filter(Boolean).join(" · ")}</span>
          </p>
        </div>
        {item.missing ? (
          // It doesn't fit on a phone, where the menu next to it does the same.
          <Button variant="outline" size="sm" onClick={() => addLinks(item.url)} className="max-sm:hidden">
            {t.library.again}
          </Button>
        ) : (
          <Tooltip text={revealLabel()}>
            <Button variant="ghost" size="icon" onClick={() => void core.reveal(item.path)} className="-mr-3 size-8 text-muted-foreground hover:text-foreground">
              <FolderOpen />
            </Button>
          </Tooltip>
        )}
        <Menu
          align="end"
          label={t.library.more}
          trigger={
            <Button variant="ghost" size="icon" aria-label={`${t.library.more}, ${item.title}`} className="-mr-3 size-8 text-muted-foreground hover:text-foreground">
              <Ellipsis />
            </Button>
          }
        >
          {!item.missing && <MenuItem onSelect={() => void core.open(item.path)}>{plays ? t.player.outside : t.jobs.open}</MenuItem>}
          {item.url && (
            <>
              <MenuItem onSelect={() => addLinks(item.url)}>{t.library.again}</MenuItem>
              <MenuItem onSelect={() => void core.openLink(item.url)}>{t.library.source}</MenuItem>
              <MenuItem onSelect={() => void copyText(item.url)}>{t.library.copyLink}</MenuItem>
            </>
          )}
          {item.follow && (
            <>
              <MenuSeparator />
              <MenuItem checked={item.protected} onSelect={() => void core.protect(item.id, !item.protected)}>
                {t.library.protect}
              </MenuItem>
            </>
          )}
        </Menu>
      </div>
    </UndoRow>
  );
}
