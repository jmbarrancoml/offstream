"use client";

import { useId, useState } from "react";
import { cn } from "@/lib/utils";

type SegmentedProps = {
  /** What people are choosing, like "Period". It's for screen readers and doesn't show. */
  label: string;
  /** Two to five options with short names. */
  options: { value: string; label: string; icon?: React.ReactNode }[];
  value?: string;
  defaultValue?: string;
  onChange?: (value: string) => void;
  /** Shows the icons alone. The names stay for screen readers. */
  iconsOnly?: boolean;
  size?: "sm" | "default";
  className?: string;
};

export function Segmented({ label, options, value, defaultValue = options[0]?.value, onChange, iconsOnly = false, size = "default", className }: SegmentedProps) {
  const id = useId();
  const [own, setOwn] = useState(defaultValue);
  const now = value ?? own;
  const at = options.findIndex((option) => option.value === now);

  return (
    <fieldset
      style={{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }}
      className={cn("relative inline-grid min-w-0 rounded-lg bg-muted p-0.5 text-sm font-medium", className)}
    >
      <legend className="sr-only">{label}</legend>
      {at >= 0 && (
        <span
          aria-hidden
          style={{ width: `calc((100% - 4px) / ${options.length})`, translate: `${at * 100}% 0` }}
          className="absolute inset-y-0.5 left-0.5 rounded-[calc(var(--radius)-2px)] bg-background shadow-sm ring-1 ring-foreground/5 motion-safe:transition-[translate] motion-safe:duration-200 dark:bg-foreground/15"
        />
      )}
      {options.map((option) => (
        <label
          key={option.value}
          className={cn(
            "relative flex cursor-pointer items-center justify-center gap-1.5 rounded-[calc(var(--radius)-2px)] text-muted-foreground transition-colors select-none hover:text-foreground has-checked:text-foreground has-focus-visible:ring-3 has-focus-visible:ring-ring/50 [&_svg]:size-4",
            size === "sm" ? "h-7 px-2.5 text-[13px] pointer-coarse:h-10" : "h-8 px-3.5 pointer-coarse:h-10.5",
            iconsOnly && "px-2",
          )}
        >
          <input
            type="radio"
            name={id}
            value={option.value}
            checked={option.value === now}
            onChange={() => {
              if (value === undefined) setOwn(option.value);
              onChange?.(option.value);
            }}
            className="sr-only"
          />
          {option.icon}
          <span className={cn("truncate", iconsOnly && "sr-only")}>{option.label}</span>
        </label>
      ))}
    </fieldset>
  );
}
