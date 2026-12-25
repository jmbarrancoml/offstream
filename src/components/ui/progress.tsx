import { useId } from "react";
import { cn } from "@/lib/utils";

type ProgressProps = {
  /** What is going on, like "Uploading 12 photos". */
  label: string;
  /** Leave it out when you don't know how much is left. */
  value?: number;
  max?: number;
  /** The text beside the label, like "8 of 12". By default it is the percentage. */
  detail?: string;
  className?: string;
};

export function Progress({ label, value, max = 100, detail, className }: ProgressProps) {
  const id = useId();
  const share = value === undefined ? undefined : Math.min(1, Math.max(0, value / max));
  const text = detail ?? (share === undefined ? undefined : `${Math.round(share * 100)}%`);

  return (
    <div className={cn("w-full text-sm", className)}>
      <div className="mb-2 flex justify-between gap-4">
        <span id={id} className="font-medium">
          {label}
        </span>
        {text && <span className="text-muted-foreground tabular-nums">{text}</span>}
      </div>
      <div
        role="progressbar"
        aria-labelledby={id}
        aria-valuemin={0}
        aria-valuemax={max}
        aria-valuenow={value}
        aria-valuetext={text}
        className="h-1.5 overflow-hidden rounded-full bg-muted"
      >
        <div
          style={share === undefined ? undefined : { translate: `${(share - 1) * 100}% 0` }}
          className={cn(
            "h-full rounded-full bg-primary",
            share === undefined ? "w-2/5 animate-[progress-wait_1.4s_ease-in-out_infinite] motion-reduce:w-full motion-reduce:animate-pulse" : "transition-[translate] duration-300",
          )}
        />
      </div>
      {share === undefined && <style href="progress-wait" precedence="low">{"@keyframes progress-wait{from{translate:-100% 0}to{translate:250% 0}}"}</style>}
    </div>
  );
}
