import { Film, Music } from "lucide-react";
import { useState } from "react";
import type { Probe } from "@/core/types";
import { clock } from "@/lib/format";
import { frameAt } from "@/lib/frames";
import { cn } from "@/lib/utils";

type ThumbProps = {
  of: Pick<Probe, "thumbnail" | "duration"> & { strip?: Probe["strip"] };
  /** The length of your clips, when you don't download the whole video. */
  length?: number | null;
  /** For audio only. If there's no picture, it shows a music icon. */
  sound?: boolean;
  className?: string;
};

/** The picture of a video. If the site has its frames, you can move the pointer over it to go through the video. */
export function Thumb({ of: { thumbnail, strip, duration }, length, sound, className }: ThumbProps) {
  const Icon = sound ? Music : Film;
  const [at, setAt] = useState<{ part: number; height: number } | null>(null);
  const [broken, setBroken] = useState(false);

  return (
    <div
      onPointerMove={(event) => {
        if (!strip || !duration) return;
        const box = event.currentTarget.getBoundingClientRect();
        setAt({ part: Math.min(Math.max((event.clientX - box.left) / box.width, 0), 0.999), height: box.height });
      }}
      onPointerLeave={() => setAt(null)}
      className={cn("relative grid aspect-video shrink-0 place-items-center overflow-hidden rounded-md bg-secondary text-muted-foreground", className)}
    >
      {thumbnail && !broken ? (
        <img src={thumbnail} alt="" draggable={false} onError={() => setBroken(true)} className="size-full object-cover" />
      ) : (
        <Icon className="size-5 stroke-[1.5]" aria-hidden />
      )}
      {at && strip && duration && (
        <div aria-hidden className="absolute inset-0 bg-black">
          <i className="mx-auto block h-full" style={{ width: (at.height * strip.width) / strip.height, ...frameAt(strip, duration, at.part * duration, at.height) }} />
          <span className="absolute bottom-0 left-0 h-0.5 bg-white" style={{ width: `${at.part * 100}%` }} />
        </div>
      )}
      {duration !== null && (
        <span className="absolute right-1 bottom-1 rounded bg-black/75 px-1 text-[0.6875rem] leading-4 font-medium text-white tabular-nums">{clock(at ? at.part * duration : (length ?? duration))}</span>
      )}
    </div>
  );
}
