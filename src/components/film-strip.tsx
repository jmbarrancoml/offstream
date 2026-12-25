import { useLayoutEffect, useRef, useState } from "react";
import type { Clip, Strip } from "@/core/types";
import { clock } from "@/lib/format";
import { frameAt } from "@/lib/frames";
import { cn } from "@/lib/utils";
import { t } from "@/text/text";

type FilmStripProps = {
  strip: Strip | null;
  duration: number;
  /** The clips to keep. Empty means the whole video. */
  clips: Clip[];
  /** Pass it to let people drag the ends. */
  onChange?: (clips: Clip[]) => void;
  /** From 0 to 1. The frames get their colour as the video downloads. */
  progress?: number;
  className?: string;
};

/** The video as a row of frames. You drag the ends to cut a clip, and it also shows the progress of the download. */
export function FilmStrip({ strip, duration, clips, onChange, progress, className }: FilmStripProps) {
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState({ width: 0, height: 0 });
  const [at, setAt] = useState<number | null>(null);

  useLayoutEffect(() => {
    const watch = new ResizeObserver(([entry]) => setSize({ width: entry.contentRect.width, height: entry.contentRect.height }));
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);

  const parts = clips.length ? clips : [{ from: 0, to: duration }];
  const kept = parts.reduce((total, part) => total + part.to - part.from, 0);
  // The clips fill one after another, in the order they download.
  let arrived = (progress ?? 1) * kept;
  const filled = parts.map(({ from, to }) => {
    const length = Math.min(to - from, Math.max(0, arrived));
    arrived -= length;
    return { from, to: from + length };
  });
  const percent = (seconds: number) => `${(Math.min(Math.max(seconds / duration, 0), 1) * 100).toFixed(3)}%`;
  const timeAt = (x: number) => {
    const edge = box.current!.getBoundingClientRect();
    return Math.min(Math.max((x - edge.left) / edge.width, 0), 1) * duration;
  };

  // You can drag the ends when there's one clip. With more, you edit them in the options.
  const editable = onChange && parts.length === 1;
  const frames = strip && size.width > 0 && <Frames strip={strip} duration={duration} width={size.width} height={size.height} />;

  return (
    <div
      ref={box}
      onPointerMove={(event) => onChange && setAt(timeAt(event.clientX))}
      onPointerLeave={() => setAt(null)}
      className={cn("relative h-10 rounded-md bg-secondary", className)}
    >
      <div className="absolute inset-0 overflow-hidden rounded-[inherit] opacity-35 grayscale" aria-hidden>
        {frames}
      </div>
      {filled.map((part, i) => (
        <div
          key={i}
          aria-hidden
          className={cn("absolute inset-0 overflow-hidden rounded-[inherit]", progress !== undefined && "transition-[clip-path] duration-500 ease-linear", !strip && "bg-foreground/30")}
          style={{ clipPath: `inset(0 calc(100% - ${percent(part.to)}) 0 ${percent(part.from)})` }}
        >
          {frames}
        </div>
      ))}
      {editable && (
        <Ends
          clip={parts[0]}
          duration={duration}
          percent={percent}
          timeAt={timeAt}
          onChange={(clip) => onChange(clip.from <= 0.05 && clip.to >= duration - 0.05 ? [] : [clip])}
        />
      )}
      {at !== null && (
        <span
          aria-hidden
          className="pointer-events-none absolute -top-7 z-10 -translate-x-1/2 rounded-md bg-primary px-1.5 py-0.5 text-xs text-primary-foreground tabular-nums"
          style={{ left: percent(at) }}
        >
          {clock(at)}
        </span>
      )}
    </div>
  );
}

function Frames({ strip, duration, width, height }: { strip: Strip; duration: number; width: number; height: number }) {
  const wide = (height * strip.width) / strip.height;
  return Array.from({ length: Math.ceil(width / wide) }, (_, i) => (
    <i
      key={i}
      className="absolute top-0 block h-full"
      style={{ left: i * wide, width: wide, ...frameAt(strip, duration, (((i + 0.5) * wide) / width) * duration, height) }}
    />
  ));
}

type EndsProps = { clip: Clip; duration: number; percent: (s: number) => string; timeAt: (x: number) => number; onChange: (clip: Clip) => void };

function Ends({ clip, duration, percent, timeAt, onChange }: EndsProps) {
  const [held, setHeld] = useState<"from" | "to" | null>(null);
  const shortest = Math.min(1, duration);

  function move(end: "from" | "to", seconds: number) {
    const time = Math.round(seconds * 10) / 10;
    onChange(end === "from" ? { ...clip, from: Math.max(0, Math.min(time, clip.to - shortest)) } : { ...clip, to: Math.min(duration, Math.max(time, clip.from + shortest)) });
  }

  return (
    <div className="pointer-events-none absolute inset-y-0 rounded-md ring-2 ring-foreground" style={{ left: percent(clip.from), right: `calc(100% - ${percent(clip.to)})` }}>
      {(["from", "to"] as const).map((end) => (
        <div
          key={end}
          role="slider"
          tabIndex={0}
          aria-label={end === "from" ? t.draft.clipFrom : t.draft.clipTo}
          aria-valuemin={0}
          aria-valuemax={Math.round(duration)}
          aria-valuenow={Math.round(clip[end])}
          aria-valuetext={clock(clip[end])}
          onPointerDown={(event) => {
            event.preventDefault();
            event.currentTarget.setPointerCapture(event.pointerId);
            event.currentTarget.focus();
            setHeld(end);
          }}
          onPointerMove={(event) => held === end && move(end, timeAt(event.clientX))}
          onPointerUp={() => setHeld(null)}
          onKeyDown={(event) => {
            const step = event.shiftKey ? 10 : event.altKey ? 0.1 : 1;
            const to = { ArrowLeft: clip[end] - step, ArrowRight: clip[end] + step, Home: end === "from" ? 0 : clip.from, End: end === "from" ? clip.to : duration }[event.key];
            if (to === undefined) return;
            event.preventDefault();
            move(end, to);
          }}
          className={cn(
            "pointer-events-auto absolute -inset-y-0.5 flex w-3 cursor-ew-resize touch-none items-center justify-center bg-foreground outline-none after:absolute after:-inset-x-1.5 after:inset-y-0 focus-visible:ring-3 focus-visible:ring-ring/50",
            end === "from" ? "-left-0.5 rounded-l-md" : "-right-0.5 rounded-r-md",
          )}
        >
          <span className="h-3 w-0.5 rounded-full bg-background" />
        </div>
      ))}
    </div>
  );
}
