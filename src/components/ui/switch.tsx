"use client";

import { cn } from "@/lib/utils";

type SwitchProps = Omit<React.ComponentProps<"input">, "type" | "role"> & {
  /** Name what is on, like "Email me the invoice". The words stay the same when it is off. */
  label: React.ReactNode;
  hint?: React.ReactNode;
};

export function Switch({ label, hint, className, ...props }: SwitchProps) {
  return (
    <label className={cn("flex w-full cursor-pointer items-start justify-between gap-6 py-1.5 text-sm has-disabled:cursor-not-allowed has-disabled:opacity-50 pointer-coarse:py-2.5", className)}>
      <span>
        <span className="font-medium">{label}</span>
        {hint && <span className="block text-[13px] leading-snug text-muted-foreground">{hint}</span>}
      </span>
      <input
        type="checkbox"
        role="switch"
        className={cn(
          "relative h-5 w-8.5 shrink-0 cursor-[inherit] appearance-none rounded-full bg-foreground/20 transition-colors outline-none checked:bg-primary focus-visible:ring-3 focus-visible:ring-ring/50",
          "before:absolute before:top-0.5 before:left-0.5 before:size-4 before:rounded-full before:bg-white before:shadow-sm before:transition-[translate,width] checked:before:translate-x-3.5 checked:before:bg-primary-foreground",
          // The knob stretches while you press it.
          "active:before:w-4.5 checked:active:before:translate-x-3",
        )}
        {...props}
      />
    </label>
  );
}
