"use client";

import { cn } from "@/lib/utils";

type CheckboxProps = Omit<React.ComponentProps<"input">, "type"> & {
  label: React.ReactNode;
  hint?: React.ReactNode;
  /** For a "select all" when only some are selected. */
  indeterminate?: boolean;
};

export function Checkbox({ label, hint, indeterminate = false, className, ...props }: CheckboxProps) {
  return (
    // The label holds the box and the text, so all of it takes the click.
    <label className={cn("flex cursor-pointer items-start gap-2.5 py-1 text-sm has-disabled:cursor-not-allowed has-disabled:opacity-50 pointer-coarse:py-2.5", className)}>
      <span className="relative mt-0.5 grid size-4 shrink-0 place-items-center">
        <input
          type="checkbox"
          ref={(box) => {
            if (box) box.indeterminate = indeterminate;
          }}
          className="peer size-full cursor-[inherit] appearance-none rounded-[5px] border border-input bg-background shadow-xs outline-none checked:border-primary checked:bg-primary indeterminate:border-primary indeterminate:bg-primary focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive"
          {...props}
        />
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2.25" strokeLinecap="round" strokeLinejoin="round" className="pointer-events-none absolute size-3 text-primary-foreground opacity-0 peer-checked:opacity-100 peer-indeterminate:opacity-100" aria-hidden>
          <path d={indeterminate ? "M4 8h8" : "m3 8 3.5 3.5L13 5"} />
        </svg>
      </span>
      <span>
        <span className="font-medium">{label}</span>
        {hint && <span className="block text-[13px] leading-snug text-muted-foreground">{hint}</span>}
      </span>
    </label>
  );
}
