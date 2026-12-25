import { useState } from "react";
import { cn } from "@/lib/utils";

type EditableNameProps = {
  value: string;
  /** Says what the name is of, for screen readers. */
  label: string;
  onChange: (value: string) => void;
  className?: string;
};

/** A name that you change by pressing it. Enter saves and Escape leaves it as it was. */
export function EditableName({ value, label, onChange, className }: EditableNameProps) {
  const [draft, setDraft] = useState<string | null>(null);

  function save() {
    const next = draft?.trim();
    if (next && next !== value) onChange(next);
    setDraft(null);
  }

  if (draft === null)
    return (
      <button
        type="button"
        title={value}
        onClick={() => setDraft(value)}
        className={cn("-mx-1 block max-w-full cursor-text truncate rounded px-1 text-left font-medium outline-none hover:bg-accent focus-visible:ring-3 focus-visible:ring-ring/50", className)}
      >
        {value}
      </button>
    );
  return (
    <input
      autoFocus
      aria-label={label}
      value={draft}
      onFocus={(event) => event.currentTarget.select()}
      onChange={(event) => setDraft(event.target.value)}
      onBlur={save}
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.key === "Enter") save();
        if (event.key === "Escape") setDraft(null);
      }}
      className={cn("-mx-1 block w-full rounded bg-background px-1 font-medium ring-2 ring-ring outline-none", className)}
    />
  );
}
