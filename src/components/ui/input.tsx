"use client";

import { cn } from "@/lib/utils";

type InputProps = React.ComponentProps<"input"> & {
  /** An icon, a currency or "https://" before the text. */
  start?: React.ReactNode;
  /** A unit, a button or a note after the text. */
  end?: React.ReactNode;
};

export function Input({ start, end, className, ...props }: InputProps) {
  return (
    <div
      // A click on the icon or the padding goes to the field.
      onMouseDown={(event) => {
        if ((event.target as Element).closest("input, button, a")) return;
        event.preventDefault();
        event.currentTarget.querySelector("input")?.focus();
      }}
      className={cn(
        "flex h-9 w-full cursor-text items-center gap-2 rounded-lg border border-input bg-background px-3 text-sm shadow-xs transition-[border-color,box-shadow] pointer-coarse:h-11 pointer-coarse:text-base",
        "has-[input:focus-visible]:border-ring has-[input:focus-visible]:ring-3 has-[input:focus-visible]:ring-ring/30",
        "has-[input[aria-invalid=true]]:border-destructive has-[input[aria-invalid=true]:focus-visible]:ring-destructive/25",
        "has-[input:disabled]:cursor-not-allowed has-[input:disabled]:opacity-50",
        className,
      )}
    >
      {start && <span className="flex shrink-0 text-muted-foreground [&_svg]:size-4">{start}</span>}
      <input
        className="h-full w-full min-w-0 flex-1 bg-transparent outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed"
        {...props}
      />
      {end && <span className="flex shrink-0 items-center text-muted-foreground [&_svg]:size-4">{end}</span>}
    </div>
  );
}
