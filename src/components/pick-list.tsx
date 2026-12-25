import { useId } from "react";
import { cn } from "@/lib/utils";

type PickListProps<T extends string> = {
  label: string;
  options: { value: T; label: React.ReactNode; hint?: React.ReactNode }[];
  value: T;
  onChange: (value: T) => void;
  className?: string;
};

/** One answer out of a list that is too long, or too wordy, for a segmented control. */
export function PickList<T extends string>({ label, options, value, onChange, className }: PickListProps<T>) {
  const id = useId();
  return (
    <fieldset className={cn("-mx-2 flex flex-col", className)}>
      <legend className="sr-only">{label}</legend>
      {options.map((option) => (
        <label
          key={option.value}
          className="flex cursor-pointer items-center gap-2.5 rounded-lg px-2 py-1.5 hover:bg-accent has-focus-visible:ring-3 has-focus-visible:ring-ring/50"
        >
          <input type="radio" name={id} checked={option.value === value} onChange={() => onChange(option.value)} className="peer sr-only" />
          <span aria-hidden className="size-4 shrink-0 rounded-full border border-input bg-background peer-checked:border-[5px] peer-checked:border-primary" />
          <span className="min-w-0 flex-1 text-pretty">{option.label}</span>
          {option.hint && <span className="shrink-0 text-[0.8125rem] text-muted-foreground tabular-nums">{option.hint}</span>}
        </label>
      ))}
    </fieldset>
  );
}
