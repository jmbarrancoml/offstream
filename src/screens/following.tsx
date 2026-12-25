import { ChevronDown, Ellipsis, RefreshCw, Rss } from "lucide-react";
import { useState } from "react";
import { SavedInput } from "@/components/saved-input";
import { Toolbar } from "@/components/toolbar";
import { TroubleNote } from "@/components/trouble-note";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { Switch } from "@/components/ui/switch";
import { toast } from "@/components/ui/toast";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Follow, Rules } from "@/core/types";
import { bytes, day, moment } from "@/lib/format";
import { copyText } from "@/lib/here";
import { cn } from "@/lib/utils";
import { Word, Words } from "@/sentence/sentence";
import { go, useApp } from "@/state";
import { t } from "@/text/text";

/** The channels and lists that the app looks at by itself. */
export function Following() {
  const follows = useApp((state) => state.follows);

  async function addFile() {
    const added = await core.followFile();
    if (added !== null) toast(t.following.added(added));
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <Toolbar>
        <h1 data-tauri-drag-region className="flex-1 font-medium">
          {t.nav.following}
        </h1>
        {follows.length > 0 && (
          <Button variant="outline" size="sm" onClick={() => void core.checkFollows()}>
            <RefreshCw />
            {t.following.check}
          </Button>
        )}
        <Menu
          align="end"
          label={t.library.more}
          trigger={
            <Button variant="ghost" size="icon" aria-label={t.library.more} className="text-muted-foreground">
              <Ellipsis />
            </Button>
          }
        >
          <MenuItem onSelect={() => void addFile()}>{t.following.file}</MenuItem>
        </Menu>
      </Toolbar>
      <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-8">
        <div className="mx-auto max-w-3xl">
          {follows.length > 0 ? (
            <ul className="divide-y rounded-xl border bg-background shadow-xs">
              {follows.map((follow) => (
                <li key={follow.id}>
                  <Row follow={follow} />
                </li>
              ))}
            </ul>
          ) : (
            <EmptyState
              className="pt-[18vh]"
              icon={<Rss />}
              title={t.following.empty}
              text={t.following.emptyText}
              action={
                <Tooltip text={t.following.fileHint} side="bottom">
                  <Button variant="outline" onClick={() => void addFile()}>
                    {t.following.file}
                  </Button>
                </Tooltip>
              }
            />
          )}
        </div>
      </div>
    </div>
  );
}

function Row({ follow }: { follow: Follow }) {
  const items = useApp((state) => state.library);
  const [open, setOpen] = useState(false);
  const mine = items.filter((item) => item.follow === follow.id);
  const save = (patch: Partial<Follow>) => void core.saveFollow({ ...follow, ...patch });
  const cover = follow.thumbnail ?? mine[0]?.thumbnail;

  return (
    <div className="px-4 py-3">
      <div className="flex items-start gap-3">
        <div className={cn("mt-0.5 grid size-10 shrink-0 place-items-center overflow-hidden rounded-full bg-secondary text-muted-foreground", follow.paused && "opacity-60")}>{cover ? <img src={cover} alt="" className="size-full object-cover" /> : <Rss className="size-4" aria-hidden />}</div>
        <div className="min-w-0 flex-1">
          <p className={cn("truncate font-medium", follow.paused && "text-muted-foreground")} title={follow.title}>
            {follow.title}
          </p>
          <p className="truncate text-[0.8125rem] text-muted-foreground tabular-nums">
            {[follow.paused ? t.following.paused : follow.checked ? t.following.checked(moment(follow.checked)) : t.following.never, mine.length > 0 && t.following.has(mine.length, bytes(mine.reduce((total, item) => total + item.bytes, 0)))]
              .filter(Boolean)
              .join(" · ")}
          </p>
          <RulesSentence follow={follow} save={save} />
          {follow.trouble && <TroubleNote trouble={follow.trouble} url={follow.url} onRetry={() => core.checkFollows(follow.id)} />}
        </div>
        <Button variant="ghost" size="icon" aria-label={t.following.rules} aria-expanded={open} onClick={() => setOpen(!open)} className="size-8 text-muted-foreground">
          <ChevronDown className={cn("motion-safe:transition-transform", open && "rotate-180")} />
        </Button>
        <Menu
          align="end"
          label={follow.title}
          trigger={
            <Button variant="ghost" size="icon" aria-label={`${t.library.more}, ${follow.title}`} className="-ml-2 size-8 text-muted-foreground">
              <Ellipsis />
            </Button>
          }
        >
          <MenuItem onSelect={() => void core.checkFollows(follow.id)}>{t.following.checkOne}</MenuItem>
          <MenuItem onSelect={() => save({ paused: !follow.paused })}>{follow.paused ? t.following.resume : t.following.pause}</MenuItem>
          <MenuItem onSelect={() => void core.openLink(follow.url)}>{t.library.source}</MenuItem>
          <MenuItem onSelect={() => void copyFeed(follow.id)}>{t.following.podcast}</MenuItem>
          <MenuSeparator />
          <MenuItem destructive onSelect={() => void core.unfollow(follow.id)}>
            {t.following.stop}
          </MenuItem>
        </Menu>
      </div>
      {open && <MoreRules follow={follow} save={save} />}
    </div>
  );
}

/** Copies the address that a podcast app needs. Without the page for the phone there is none, and Settings turns it on. */
async function copyFeed(id: string) {
  const address = await core.feedAddress(id);
  if (!address) return go("settings", t.settings.remote);
  await copyText(address);
  toast(t.following.podcastCopied);
}

type EditProps = { follow: Follow; save: (patch: Partial<Follow>) => void };

/** The last Monday, as YYYY-MM-DD in the time of this computer. */
function thisWeek(): string {
  const date = new Date();
  date.setDate(date.getDate() - ((date.getDay() + 6) % 7));
  return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
}

function RulesSentence({ follow: { rules, keep }, save }: EditProps) {
  const change = (patch: Partial<Rules>) => save({ rules: { ...rules, ...patch } });
  const { skip, from, most, keep: kept } = t.following;
  const skipped = [rules.noShorts && skip.shorts, rules.noLives && skip.lives, rules.noMembers && skip.members].filter((one) => typeof one === "string");
  const year = new Date().getFullYear();

  const words = t.following.sentence<React.ReactNode>(
    <Word label={skip.label} text={skipped.length ? skip.but(new Intl.ListFormat(t.locale).format(skipped)) : skip.all}>
      <MenuItem checked={rules.noShorts} onSelect={() => change({ noShorts: !rules.noShorts })}>
        {skip.shortsItem}
      </MenuItem>
      <MenuItem checked={rules.noLives} onSelect={() => change({ noLives: !rules.noLives })}>
        {skip.livesItem}
      </MenuItem>
      <MenuItem checked={rules.noMembers} onSelect={() => change({ noMembers: !rules.noMembers })}>
        {skip.membersItem}
      </MenuItem>
    </Word>,
    <Word label={from.label} text={rules.from ? from.since(day(Date.parse(`${rules.from}T12:00`) / 1000)) : from.any}>
      <MenuItem selected={!rules.from} onSelect={() => change({ from: null })}>
        {from.anyItem}
      </MenuItem>
      <MenuItem selected={rules.from === thisWeek()} onSelect={() => change({ from: thisWeek() })}>
        {from.weekItem}
      </MenuItem>
      {[year, year - 1, year - 2].map((one) => (
        <MenuItem key={one} selected={rules.from === `${one}-01-01`} onSelect={() => change({ from: `${one}-01-01` })}>
          {from.yearItem(one)}
        </MenuItem>
      ))}
    </Word>,
    <Word label={most.label} text={rules.perDay ? most.perDay(rules.perDay) : most.any}>
      <MenuItem selected={!rules.perDay} onSelect={() => change({ perDay: null })}>
        {most.anyItem}
      </MenuItem>
      {[1, 3, 5, 10].map((n) => (
        <MenuItem key={n} selected={rules.perDay === n} onSelect={() => change({ perDay: n })}>
          {most.perDayItem(n)}
        </MenuItem>
      ))}
    </Word>,
    <Word label={kept.label} text={keep.count ? kept.last(keep.count) : keep.days ? kept.days(keep.days) : kept.all}>
      <MenuItem selected={!keep.count && !keep.days} onSelect={() => save({ keep: { count: null, days: null } })}>
        {kept.allItem}
      </MenuItem>
      <MenuSeparator />
      {[5, 20, 50].map((n) => (
        <MenuItem key={n} selected={keep.count === n} onSelect={() => save({ keep: { count: n, days: null } })}>
          {kept.lastItem(n)}
        </MenuItem>
      ))}
      <MenuSeparator />
      {[7, 30, 90].map((n) => (
        <MenuItem key={n} selected={keep.days === n} onSelect={() => save({ keep: { count: null, days: n } })}>
          {kept.daysItem(n)}
        </MenuItem>
      ))}
      <p className="max-w-60 px-2.5 pt-1.5 pb-1 text-xs text-muted-foreground">{kept.hint}</p>
    </Word>,
  );
  return <Words words={words} className="mt-1 leading-7 text-pretty" />;
}

function MoreRules({ follow, save }: EditProps) {
  const { rules } = follow;
  const change = (patch: Partial<Rules>) => save({ rules: { ...rules, ...patch } });
  return (
    <div className="mt-3 ml-13 grid gap-3 border-t pt-3 sm:grid-cols-2">
      <Written label={t.following.with} hint={t.following.wordsHint} value={rules.with} onSave={(words) => change({ with: words })} />
      <Written label={t.following.without} hint={t.following.wordsHint} value={rules.without} onSave={(words) => change({ without: words })} />
      {(["shortest", "longest"] as const).map((end) => (
        <Written
          key={end}
          label={t.following[end]}
          unit={t.following.minutes}
          value={rules[end] === null ? "" : String(rules[end] / 60)}
          onSave={(minutes) => {
            const number = Number(minutes.replace(",", "."));
            change({ [end]: minutes.trim() && number > 0 ? number * 60 : null });
          }}
        />
      ))}
      <div className="sm:col-span-2">
        <Switch label={t.following.quiet} checked={follow.quiet} onChange={(event) => save({ quiet: event.target.checked })} />
      </div>
    </div>
  );
}

type WrittenProps = { label: string; hint?: string; unit?: string; value: string; onSave: (value: string) => void };

function Written({ label, hint, unit, value, onSave }: WrittenProps) {
  return (
    <label className="flex flex-col gap-1 text-[0.8125rem]">
      {label}
      <SavedInput value={value} onSave={onSave} placeholder={hint} end={unit} className="h-8" />
    </label>
  );
}
