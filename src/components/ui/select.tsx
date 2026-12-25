import { cn } from "@/lib/utils";

type SelectProps = Omit<React.ComponentProps<"select">, "multiple" | "size"> & {
  /** Shown until someone chooses. */
  placeholder?: string;
};

/** The browser's own select, so a phone opens its picker. Put `<option>` and `<optgroup>` inside. */
export function Select({ placeholder, className, children, value, defaultValue, ...props }: SelectProps) {
  return (
    <div className={cn("relative w-full", className)}>
      <select
        value={value}
        defaultValue={value === undefined ? (defaultValue ?? (placeholder ? "" : undefined)) : undefined}
        className={cn(
          "h-9 w-full cursor-pointer appearance-none truncate rounded-lg border border-input bg-background pr-9 pl-3 text-sm shadow-xs transition-[border-color,box-shadow] outline-none pointer-coarse:h-11 pointer-coarse:text-base",
          "focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/30 aria-invalid:border-destructive disabled:cursor-not-allowed disabled:opacity-50",
          "has-[option[value='']:checked]:text-muted-foreground [&_option]:text-foreground",
        )}
        {...props}
      >
        {placeholder && (
          <option value="" disabled hidden>
            {placeholder}
          </option>
        )}
        {children}
      </select>
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" className="pointer-events-none absolute top-1/2 right-3 size-4 -translate-y-1/2 text-muted-foreground" aria-hidden>
        <path d="m5 6 3-3 3 3M5 10l3 3 3-3" />
      </svg>
    </div>
  );
}
