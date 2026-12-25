import { Button } from "@/components/ui/button";
import { core } from "@/core/core";
import { cn } from "@/lib/utils";
import { t } from "@/text/text";

type FilePlaceProps = {
  value: string | null;
  /** The text to show when there's no value. */
  none?: string;
  pick: () => Promise<string | null>;
  onChange: (value: string | null) => void;
  /** Adds a button that clears the value. */
  clears?: boolean;
  button: string;
  className?: string;
};

/** A folder or a file, with the button that changes it. */
export function FilePlace({ value, none, pick, onChange, clears, button, className }: FilePlaceProps) {
  return (
    <div className={cn("flex min-w-0 items-center gap-2", className)}>
      <span className={cn("min-w-0 flex-1 truncate", !value && "text-muted-foreground")} title={value ?? undefined} data-selectable>
        {value?.replace(/^\/Users\/[^/]+/, "~") ?? none}
      </span>
      {value && clears && (
        <Button variant="ghost" size="sm" onClick={() => onChange(null)}>
          {t.settings.clear}
        </Button>
      )}
      {core.local && (
        <Button
          variant="outline"
          size="sm"
          onClick={async () => {
            const chosen = await pick();
            if (chosen) onChange(chosen);
          }}
        >
          {button}
        </Button>
      )}
    </div>
  );
}
