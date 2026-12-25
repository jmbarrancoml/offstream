import { Bookmark, ChevronDown, SlidersHorizontal, X } from "lucide-react";
import { useEffect, useState } from "react";
import { EditableName } from "@/components/editable-name";
import { FilmStrip } from "@/components/film-strip";
import { Finder } from "@/components/finder";
import { Thumb } from "@/components/thumb";
import { TroubleNote } from "@/components/trouble-note";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Choice, Origin, Plan, Probe } from "@/core/types";
import { address, bytes, wait } from "@/lib/format";
import { revealLabel } from "@/lib/here";
import { cn } from "@/lib/utils";
import { VideoList } from "@/screens/video-list";
import { Sentence } from "@/sentence/sentence";
import { applyRecipe, choose, closeOptions, download, openOptions, read, removeDraft, saveRecipe, takeWhole, useApp, type Draft } from "@/state";
import { t } from "@/text/text";

/** The card of a link that you haven't downloaded yet. */
export function DraftCard({ draft, main }: { draft: Draft; main: boolean }) {
  const { id, probe, choice, plan } = draft;
  const open = useApp((state) => state.open?.id === id);

  return (
    <article className={cn("relative rounded-xl border bg-background p-4 shadow-xs", open && "border-foreground/35")}>
      <div className="absolute top-2 right-2">
        <Tooltip text={t.draft.remove}>
          <Button variant="ghost" size="icon" onClick={() => removeDraft(id)} className="size-8 text-muted-foreground">
            <X />
          </Button>
        </Tooltip>
      </div>
      {probe && choice && plan ? <Known draft={draft} probe={probe} choice={choice} plan={plan} main={main} open={open} /> : <Unknown draft={draft} />}
    </article>
  );
}

/** The card while the app reads the link, or if it can't read it. */
function Unknown({ draft: { id, url, words, trouble, armed } }: { draft: Draft }) {
  return (
    <div className="flex min-h-18 flex-col justify-center gap-1 pr-8">
      <p className="truncate font-medium" data-selectable>
        {words ? t.list.results(words) : address(url)}
      </p>
      {trouble ? (
        <>
          <TroubleNote trouble={trouble} url={url} onRetry={() => read(id)} onStarted={() => removeDraft(id)} />
          {trouble.kind === "unsupported" && core.local && !words && <Finder id={id} url={url} />}
        </>
      ) : (
        <p role="status" className="flex items-center gap-2 text-muted-foreground">
          <span aria-hidden className="size-3.5 rounded-full border-2 border-foreground/20 border-t-foreground motion-safe:animate-spin" />
          {armed ? t.draft.armed : words ? t.draft.searching : t.draft.reading}
        </p>
      )}
    </div>
  );
}

type KnownProps = { draft: Draft; probe: Probe; choice: Choice; plan: Plan; main: boolean; open: boolean };

function Known({ draft, probe, choice, plan, main, open }: KnownProps) {
  const { id, list, had, whole, words, marks } = draft;
  // The results of a search start open, so you can choose.
  const [videos, setVideos] = useState(list?.kind === "search");
  const nothing = list !== null && !draft.follow && !marks.some((mark) => mark.on);
  const title = words ? t.list.results(words) : probe.title;
  const time = list?.entries.reduce((total, entry) => total + (entry.duration ?? 0), 0);

  return (
    <div className="flex flex-col gap-3">
      <div className="flex gap-4">
        <Thumb of={list ? { ...probe, thumbnail: probe.thumbnail ?? list.entries[0]?.thumbnail ?? null, duration: null } : probe} sound={choice.take === "sound"} className="w-32 self-start max-sm:w-20" />
        <div className="min-w-0 flex-1">
          <div className="pr-8">
            {list ? (
              <p className="truncate font-medium" title={title}>
                {title}
              </p>
            ) : (
              <EditableName value={choice.name ?? probe.title} label={t.details.name} onChange={(name) => void choose(id, { name: name === probe.title ? null : name })} />
            )}
            <p className="truncate text-[0.8125rem] text-muted-foreground tabular-nums">
              {(list ? [t.list.total(list.entries.length, time ? wait(time) : null), probe.site] : [probe.author, probe.site]).filter(Boolean).join(" · ")}
            </p>
          </div>
          <div className="mt-1.5">
            <Sentence draft={draft} probe={probe} choice={choice} plan={plan} onChooseVideos={() => setVideos(true)} />
          </div>
        </div>
      </div>

      {had && (
        <Note text={t.draft.had} action={revealLabel()} onAction={() => void core.reveal(had)} />
      )}
      {whole && !list && <Note text={t.draft.inList} action={t.draft.getList} onAction={() => takeWhole(id)} />}
      {!list && probe.duration !== null && probe.strip && choice.take !== "extras" && (
        <FilmStrip strip={probe.strip} duration={probe.duration} clips={choice.clips} onChange={(clips) => void choose(id, { clips })} />
      )}
      {list && videos && <VideoList draft={draft} list={list} />}

      <div className="flex items-center justify-end gap-1 max-sm:flex-wrap">
        {list ? (
          <div className="flex-1 max-sm:basis-full">
            <Button variant="ghost" size="sm" aria-expanded={videos} onClick={() => setVideos(!videos)} className="-ml-3">
              {videos ? t.list.hide : t.list.show}
            </Button>
          </div>
        ) : (
          <Size plan={plan} folder={choice.folder} />
        )}
        <RecipeMenu id={id} choice={choice} />
        <Button variant="ghost" size="sm" aria-expanded={open} onClick={() => (open ? closeOptions() : openOptions(id, "picture"))}>
          <SlidersHorizontal />
          {t.draft.options}
        </Button>
        <div className="ml-1 flex">
          <Button size="sm" variant={main ? "default" : "secondary"} disabled={nothing} onClick={() => download(id)} className="rounded-r-none pr-3 pl-4">
            {t.draft.download}
          </Button>
          <When main={main} disabled={nothing} onChoose={(origin) => download(id, origin)} />
        </div>
      </div>
    </div>
  );
}

function Note({ text, action, onAction }: { text: string; action: string; onAction: () => void }) {
  return (
    <div className="flex items-center justify-between gap-3 rounded-lg bg-muted py-1.5 pr-1.5 pl-3">
      <p className="text-[0.8125rem]">{text}</p>
      <Button variant="outline" size="sm" onClick={onAction}>
        {action}
      </Button>
    </div>
  );
}

/** The next time it will be this hour, in seconds since 1970. */
function nextTime(hour: number): number {
  const date = new Date();
  date.setHours(hour, 0, 0, 0);
  if (date.getTime() <= Date.now()) date.setDate(date.getDate() + 1);
  return date.getTime() / 1000;
}

function When({ main, disabled, onChoose }: { main: boolean; disabled: boolean; onChoose: (origin: Origin) => void }) {
  return (
    <Menu
      align="end"
      label={t.draft.later}
      trigger={
        <Button size="sm" variant={main ? "default" : "secondary"} disabled={disabled} aria-label={t.draft.later} className="rounded-l-none border-l border-l-background/25 px-1.5">
          <ChevronDown />
        </Button>
      }
    >
      <MenuItem onSelect={() => onChoose({})}>{t.draft.now}</MenuItem>
      <MenuItem onSelect={() => onChoose({ startAt: Date.now() / 1000 + 3600 })}>{t.draft.inOneHour}</MenuItem>
      <MenuItem onSelect={() => onChoose({ startAt: nextTime(2) })}>{t.draft.tonight}</MenuItem>
      <MenuSeparator />
      <MenuItem onSelect={() => onChoose({ paused: true })}>{t.draft.paused}</MenuItem>
    </Menu>
  );
}

function RecipeMenu({ id, choice }: { id: string; choice: Choice }) {
  const recipes = useApp((state) => state.settings?.recipes) ?? [];
  const [naming, setNaming] = useState<string | null>(null);

  if (naming !== null)
    return (
      <form
        className="flex items-center gap-1.5"
        onSubmit={(event) => {
          event.preventDefault();
          if (naming.trim()) void saveRecipe(id, naming.trim());
          setNaming(null);
        }}
        onKeyDown={(event) => event.key === "Escape" && setNaming(null)}
      >
        <Input autoFocus aria-label={t.recipe.name} placeholder={t.recipe.name} title={t.recipe.nameHint} value={naming} onChange={(event) => setNaming(event.target.value)} className="h-8 w-44" />
        <Button type="submit" size="sm" variant="outline">
          {t.recipe.saveIt}
        </Button>
      </form>
    );

  return (
    <Menu
      align="end"
      label={t.recipe.label}
      trigger={
        <Button variant="ghost" size="sm">
          <Bookmark />
          <span className="max-w-28 truncate">{recipes.find((recipe) => recipe.id === choice.recipe)?.name ?? t.recipe.none}</span>
        </Button>
      }
    >
      {recipes.length > 0 && (
        <>
          <MenuItem selected={!choice.recipe} onSelect={() => void applyRecipe(id, null)}>
            {t.recipe.usual}
          </MenuItem>
          {recipes.map((recipe) => (
            <MenuItem key={recipe.id} selected={choice.recipe === recipe.id} onSelect={() => void applyRecipe(id, recipe.id)}>
              {recipe.name}
            </MenuItem>
          ))}
          <MenuSeparator />
        </>
      )}
      <MenuItem onSelect={() => setNaming("")}>{t.recipe.save}</MenuItem>
    </Menu>
  );
}

function Size({ plan: { bytes: size, picture }, folder }: { plan: Plan; folder: string }) {
  const [space, setSpace] = useState<number | null>(null);
  useEffect(() => {
    let here = true;
    void core.space(folder).then((left) => here && setSpace(left));
    return () => {
      here = false;
    };
  }, [folder]);

  const full = size !== null && space !== null && size > space;
  const odd = picture?.codec === "av1" || picture?.codec === "vp9";
  const about = [size === null ? t.draft.unknownSize : t.draft.about(bytes(size)), odd && t.draft.odd].filter(Boolean).join(" · ");
  return (
    <p className={cn("min-w-0 flex-1 truncate text-[0.8125rem] text-muted-foreground tabular-nums max-sm:basis-full", full && "font-medium text-destructive")} role={full ? "alert" : undefined}>
      {full ? t.draft.noSpace(bytes(space)) : about}
    </p>
  );
}
