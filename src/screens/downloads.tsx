import { ClipboardPaste, Ellipsis, EyeOff, Link2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Toolbar, toolbarField } from "@/components/toolbar";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { Kbd } from "@/components/ui/kbd";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { core } from "@/core/core";
import type { Job } from "@/core/types";
import { Options } from "@/details/options";
import { address, bytes, wait } from "@/lib/format";
import { cn } from "@/lib/utils";
import { DraftCard } from "@/screens/draft-card";
import { JobRow } from "@/screens/job-row";
import { addLinks, addReady, downloadAll, goPrivate, linksIn, look, sleepAtTheEnd, useApp } from "@/state";
import { t } from "@/text/text";

export function Downloads() {
  const drafts = useApp((state) => state.drafts);
  const jobs = useApp((state) => state.jobs);
  const hidden = useApp((state) => state.private);
  const good = drafts.filter((draft) => !draft.trouble).length;
  const of = (...states: Job["state"][]) => jobs.filter((job) => states.includes(job.state));
  const active = of("running", "paused");
  const failed = of("failed");
  const waiting = of("waiting");
  const done = of("done");
  const running = active.some((job) => job.state === "running");
  const speed = active.reduce((total, job) => total + (job.speed ?? 0), 0);
  // The time left at the current speed. It only counts the downloads whose size is known.
  const rest = [...active, ...waiting].reduce((total, job) => total + Math.max(0, (job.total ?? 0) - job.bytes), 0);
  const time = speed > 0 && rest > 0 ? wait(rest / speed) : null;

  return (
    <div className="relative flex min-h-0 flex-1">
      <div className="flex min-w-0 flex-1 flex-col">
        <Toolbar>
          <LinkField />
          <More />
        </Toolbar>
        <div className="min-h-0 flex-1 overflow-y-auto px-6 pb-8">
          <div className="mx-auto flex max-w-3xl flex-col gap-7">
            {hidden && (
              <div role="status" className="-mb-3 flex items-center gap-2.5 rounded-xl bg-foreground/6 py-1.5 pr-1.5 pl-3.5">
                <EyeOff className="size-4 text-muted-foreground" aria-hidden />
                <p className="flex-1">{t.field.privateOn}</p>
                <Button variant="ghost" size="sm" onClick={() => void goPrivate(false)}>
                  {t.field.privateOff}
                </Button>
              </div>
            )}
            {drafts.length > 0 && (
              <section aria-label={t.field.label} className="flex flex-col gap-3">
                {good > 1 && (
                  <Button onClick={downloadAll} className="self-end">
                    {t.draft.downloadAll(good)}
                  </Button>
                )}
                {drafts.map((draft) => (
                  <DraftCard key={draft.id} draft={draft} main={good === 1} />
                ))}
              </section>
            )}
            <Group
              title={t.jobs.active}
              note={speed > 0 ? t.jobs.speed(bytes(speed)) : undefined}
              jobs={active}
              action={running ? { label: t.jobs.pauseAll, run: core.pauseAll } : { label: t.jobs.resumeAll, run: core.resumeAll }}
            />
            <Group title={t.jobs.failed} jobs={failed} action={{ label: t.jobs.retryFailed, run: core.retryFailed }} />
            <Group title={t.jobs.waiting} note={time ? t.jobs.left(time) : undefined} jobs={waiting} sortable />
            <Group title={t.jobs.done} jobs={done} action={{ label: t.jobs.clearDone, run: core.clearDone }} />
            {!drafts.length && !jobs.length && (
              <EmptyState
                className="pt-[18vh]"
                icon={<Link2 />}
                title={t.empty.title}
                text={t.empty.text}
                action={
                  <Button variant="outline" onClick={() => void core.clipboard().then((text) => text && addLinks(text))}>
                    <ClipboardPaste />
                    {t.empty.paste}
                  </Button>
                }
              />
            )}
          </div>
        </div>
      </div>
      <Options />
    </div>
  );
}

function LinkField() {
  const [text, setText] = useState("");
  const ready = useApp((state) => state.drafts.some((draft) => !draft.trouble));
  const field = useRef<HTMLInputElement>(null);
  const count = useApp((state) => state.drafts.length);
  const copied = useCopied();
  const typed = text.trim();
  const isLink = linksIn(typed).length > 0;

  // When you paste a link, the focus moves to the field, so Enter downloads it.
  useEffect(() => {
    if (count) field.current?.focus();
  }, [count]);

  /** Adds the links in a text. If it has none, it searches for the text. */
  function add(value: string) {
    if (!addLinks(value)) look(value);
    setText("");
  }

  return (
    <Input
      ref={field}
      id="link"
      autoFocus
      autoComplete="off"
      spellCheck={false}
      aria-label={t.field.label}
      placeholder={copied ? t.field.copied(address(copied)) : t.field.placeholder}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onPaste={(event) => {
        const pasted = event.clipboardData.getData("text");
        if (!linksIn(pasted).length) return;
        event.preventDefault();
        event.stopPropagation();
        add(pasted);
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter") return;
        if (typed || copied) add(typed || copied!);
        else downloadAll();
      }}
      start={<Link2 />}
      end={
        typed ? (
          !isLink && (
            <span className="flex items-center gap-1.5 text-[0.8125rem]">
              <Kbd keys="enter" /> {t.field.search}
            </span>
          )
        ) : copied ? (
          <Button size="sm" variant="secondary" onClick={() => add(copied)} className="-mr-1.5 h-7">
            {t.field.useCopied} <Kbd keys="enter" />
          </Button>
        ) : ready ? (
          <span className="flex items-center gap-1.5 text-[0.8125rem] max-sm:hidden">
            <Kbd keys="enter" /> {t.field.enter}
          </span>
        ) : (
          core.local && <Kbd keys="mod+v" />
        )
      }
      className={toolbarField}
    />
  );
}

/** The menu of the field: open a file with links, private mode, and sleep when the downloads finish. */
function More() {
  const hidden = useApp((state) => state.private);
  const sleepy = useApp((state) => state.sleepy);
  return (
    <Menu
      align="end"
      label={t.field.more}
      trigger={
        <Button variant="ghost" size="icon" aria-label={t.field.more} className="text-muted-foreground">
          <Ellipsis />
        </Button>
      }
    >
      <MenuItem onSelect={() => void core.readFile().then((ready) => ready && addReady(ready))}>{t.field.file}</MenuItem>
      <MenuSeparator />
      <MenuItem checked={hidden} onSelect={() => void goPrivate(!hidden)}>
        {t.field.private}
      </MenuItem>
      <MenuItem checked={sleepy} onSelect={() => void sleepAtTheEnd(!sleepy)}>
        {t.jobs.sleep}
      </MenuItem>
    </Menu>
  );
}

/** The link you copied before coming back to the window, until you use it or paste another. */
function useCopied(): string | null {
  const on = useApp((state) => state.settings?.offerClipboard);
  const [link, setLink] = useState<string | null>(null);
  const drafts = useApp((state) => state.drafts);
  const saved = useApp((state) => state.jobs.some((job) => job.probe.url === link));
  const used = useRef(new Set<string>());

  useEffect(() => {
    for (const { url } of drafts) used.current.add(url);
    setLink((now) => (now && used.current.has(now) ? null : now));
  }, [drafts]);

  useEffect(() => {
    if (!on) return;
    const look = async () => {
      const [found] = linksIn((await core.clipboard()) ?? "");
      setLink(found && !used.current.has(found) ? found : null);
    };
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [on]);

  return on && !drafts.length && !saved ? link : null;
}

type GroupProps = { title: string; note?: string; jobs: Job[]; action?: { label: string; run: () => Promise<void> }; sortable?: boolean };

function Group({ title, note, jobs, action, sortable }: GroupProps) {
  const [dragged, setDragged] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string[]>([]);
  const last = useRef(0);
  if (!jobs.length) return null;
  const selected = jobs.filter((job) => chosen.includes(job.id));

  function move(at: number, by: 1 | -1) {
    const target = by < 0 ? jobs[at - 1]?.id : (jobs[at + 2]?.id ?? "last");
    if (target && at + by < jobs.length) void core.move(jobs[at].id, target);
  }

  /** ⌘ adds one row to the selection, and Shift adds all the rows up to it. */
  function press(event: React.MouseEvent, at: number) {
    if ((event.target as Element).closest("button, a, input, summary")) return;
    const { id } = jobs[at];
    if (event.shiftKey) {
      const [from, to] = [Math.min(at, last.current), Math.max(at, last.current)];
      setChosen([...new Set([...chosen, ...jobs.slice(from, to + 1).map((job) => job.id)])]);
    } else if (event.metaKey || event.ctrlKey) {
      setChosen(chosen.includes(id) ? chosen.filter((one) => one !== id) : [...chosen, id]);
      last.current = at;
    } else {
      setChosen([]);
      last.current = at;
    }
  }

  return (
    <section aria-label={title}>
      <div className="mb-1.5 flex h-8 items-center gap-2 px-1">
        <h2 className="font-medium">{title}</h2>
        <span className="flex-1 text-[0.8125rem] text-muted-foreground tabular-nums">{[jobs.length, note].filter(Boolean).join(" · ")}</span>
        {selected.length > 0 ? (
          <>
            <span className="text-[0.8125rem] text-muted-foreground tabular-nums">{t.jobs.selected(selected.length)}</span>
            <Button variant="ghost" size="sm" onClick={() => setChosen([])}>
              {t.jobs.unselect}
            </Button>
            <Button
              variant="ghost"
              size="sm"
              onClick={() => {
                selected.forEach((job) => void core.remove(job.id));
                setChosen([]);
              }}
              className="-mr-1"
            >
              {t.jobs.removeSelected}
            </Button>
          </>
        ) : (
          action && (
            <Button variant="ghost" size="sm" onClick={() => void action.run()} className="-mr-1">
              {action.label}
            </Button>
          )
        )}
      </div>
      <ul className="divide-y overflow-hidden rounded-xl border bg-background shadow-xs">
        {jobs.map((job, at) => (
          <li
            key={job.id}
            draggable={sortable}
            aria-selected={chosen.includes(job.id) || undefined}
            onClick={(event) => press(event, at)}
            onDragStart={(event) => {
              event.dataTransfer.effectAllowed = "move";
              event.dataTransfer.setData("application/x-job", job.id);
              setDragged(job.id);
            }}
            onDragOver={(event) => {
              if (!dragged) return;
              event.preventDefault();
              setOver(job.id);
            }}
            onDrop={(event) => {
              if (!dragged) return;
              event.preventDefault();
              if (dragged !== job.id) void core.move(dragged, job.id);
            }}
            onDragEnd={() => {
              setDragged(null);
              setOver(null);
            }}
            className={cn(
              "aria-selected:bg-accent",
              dragged === job.id && "opacity-40",
              dragged && over === job.id && dragged !== job.id && "shadow-[inset_0_2px_0_var(--foreground)]",
              jobs.length > 60 && "[contain-intrinsic-size:auto_4.5rem] [content-visibility:auto]",
            )}
          >
            <JobRow job={job} first={at === 0} onMove={sortable ? (by) => move(at, by) : undefined} />
          </li>
        ))}
      </ul>
    </section>
  );
}
