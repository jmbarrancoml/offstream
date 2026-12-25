import { ArrowUpToLine, FolderOpen, GripVertical, Pause, Play, RotateCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { FilmStrip } from "@/components/film-strip";
import { Thumb } from "@/components/thumb";
import { TroubleNote } from "@/components/trouble-note";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Job } from "@/core/types";
import { kept } from "@/lib/clips";
import { bytes, moment, wait } from "@/lib/format";
import { revealLabel } from "@/lib/here";
import { cn } from "@/lib/utils";
import { useApp } from "@/state";
import { t } from "@/text/text";

type JobRowProps = {
  job: Job;
  /** Moves the row one place. Only for waiting downloads. */
  onMove?: (by: 1 | -1) => void;
  first?: boolean;
};

export function JobRow({ job, onMove, first }: JobRowProps) {
  const compact = useApp((state) => state.settings?.compact);
  const { id, probe, choice, state } = job;
  const title = choice.name ?? probe.title;
  const moving = state === "running" || state === "paused";
  const part = job.part ?? (job.total ? Math.min(1, job.bytes / job.total) : 0);

  return (
    <div className={cn("group flex items-start gap-3 px-3", compact ? "py-2" : "py-3")}>
      {onMove && (
        <button
          type="button"
          aria-label={t.jobs.order(title)}
          onKeyDown={(event) => {
            const by = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : null;
            if (!by) return;
            event.preventDefault();
            onMove(by);
          }}
          className="-mx-1.5 self-center rounded p-0.5 text-muted-foreground opacity-0 outline-none group-hover:opacity-100 focus-visible:opacity-100 focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          <GripVertical className="size-4" aria-hidden />
        </button>
      )}
      {!compact && <Thumb of={probe} length={kept(choice.clips)} sound={choice.take === "sound"} className="w-20" />}
      <div className="min-w-0 flex-1">
        <p className="truncate font-medium" title={title}>
          {title}
        </p>
        {state === "failed" && job.trouble && !job.retryAt ? (
          <TroubleNote trouble={job.trouble} url={probe.url} onRetry={(patch) => core.retry(id, patch)} />
        ) : (
          <p className="truncate text-[0.8125rem] text-muted-foreground tabular-nums">
            <Status job={job} />
          </p>
        )}
        {moving && (
          <div role="progressbar" aria-label={title} aria-valuenow={Math.round(part * 100)} className="mt-2">
            <FilmStrip strip={compact ? null : probe.strip} duration={probe.duration ?? 1} clips={choice.clips} progress={part} className={compact || !probe.strip ? "h-1 rounded-full" : "h-7"} />
          </div>
        )}
      </div>
      <div className="flex shrink-0 items-center self-center">
        {state === "running" && <Act text={t.jobs.pause} icon={<Pause className="fill-current stroke-0" />} run={() => core.pause(id)} />}
        {state === "paused" && <Act text={t.jobs.resume} icon={<Play className="fill-current stroke-0" />} run={() => core.resume(id)} />}
        {state === "waiting" && job.startAt !== null && <Act text={t.jobs.startNow} icon={<Play className="fill-current stroke-0" />} run={() => core.resume(id)} />}
        {state === "waiting" && job.startAt === null && !first && <Act text={t.jobs.first} icon={<ArrowUpToLine />} run={() => core.move(id, "first")} />}
        {state === "failed" && job.retryAt && <Act text={t.jobs.retry} icon={<RotateCw />} run={() => core.retry(id)} />}
        {state === "done" && job.files[0] && <Act text={revealLabel()} icon={<FolderOpen />} run={() => core.reveal(job.files[0])} />}
        <Act text={state === "done" ? t.jobs.hide : t.jobs.stop} icon={<X />} run={() => core.remove(id)} />
      </div>
    </div>
  );
}

function Act({ text, icon, run }: { text: string; icon: React.ReactNode; run: () => unknown }) {
  return (
    <Tooltip text={text}>
      <Button variant="ghost" size="icon" onClick={() => void run()} className="size-8 text-muted-foreground hover:text-foreground">
        {icon}
      </Button>
    </Tooltip>
  );
}

function Status({ job }: { job: Job }) {
  const now = useSeconds(job.retryAt !== null);
  if (job.retryAt !== null && job.trouble) return `${t.trouble[job.trouble.kind].title} · ${t.jobs.retryIn(wait(job.retryAt - now))}`;
  const size = job.total ? t.jobs.of(bytes(job.bytes), bytes(job.total)) : job.bytes ? bytes(job.bytes) : null;
  const total = job.total !== null && bytes(job.total);
  // A video from a list shows the list and its place in it, instead of the author.
  const from = job.list ? t.jobs.inList(job.list.place, job.list.count, job.list.title) : job.probe.author;
  const parts: Record<Job["state"], (string | null | false)[]> = {
    waiting: [job.startAt !== null && t.jobs.startsAt(moment(job.startAt)), from, total],
    running: [t.jobs.step[job.step], job.part === null ? size : `${Math.round(job.part * 100)}%`, job.speed !== null && t.jobs.speed(bytes(job.speed)), job.left !== null && t.jobs.left(wait(job.left))],
    paused: [t.jobs.paused, size],
    failed: [],
    done: [from, total],
  };
  return parts[job.state].filter(Boolean).join(" · ");
}

/** The current time, updated once a second while `on` is true. */
function useSeconds(on: boolean): number {
  const [now, setNow] = useState(() => Date.now() / 1000);
  useEffect(() => {
    if (!on) return;
    const timer = window.setInterval(() => setNow(Date.now() / 1000), 1000);
    return () => window.clearInterval(timer);
  }, [on]);
  return now;
}
