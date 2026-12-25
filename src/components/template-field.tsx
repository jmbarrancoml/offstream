import { useRef } from "react";
import { Input } from "@/components/ui/input";
import { t } from "@/text/text";

export type Sample = { title: string; author: string; date: string; quality: string; site: string; id: string; list: string };

type TemplateFieldProps = {
  value: string | null;
  /** What to fill the pieces with in the example. */
  sample: Sample;
  onChange: (value: string | null) => void;
};

/** How to build the name of a file, with pieces like {title}. It shows how a name would look. */
export function TemplateField({ value, sample, onChange }: TemplateFieldProps) {
  const field = useRef<HTMLInputElement>(null);
  const values = { ...sample, year: sample.date.slice(0, 4), number: "01" };
  const example = (value ?? "").replace(/\{(\w+)\}/g, (piece, name) => values[name as keyof typeof values] ?? piece);

  function add(piece: string) {
    const input = field.current!;
    const text = value ?? "";
    const from = input.selectionStart ?? text.length;
    const before = text.slice(0, from);
    // Two pieces together need something between them.
    const added = `${before && !/[\s(\[/_-]$/.test(before) ? " - " : ""}{${piece}}`;
    onChange(before + added + text.slice(input.selectionEnd ?? from));
    requestAnimationFrame(() => {
      input.focus();
      input.setSelectionRange(from + added.length, from + added.length);
    });
  }

  return (
    <div className="flex min-w-0 flex-col gap-2">
      <Input ref={field} aria-label={t.details.template} placeholder="{title}" spellCheck={false} value={value ?? ""} onChange={(event) => onChange(event.target.value || null)} />
      <div className="flex flex-wrap gap-1">
        {(Object.keys(t.details.pieces) as (keyof typeof t.details.pieces)[]).map((piece) => (
          <button
            key={piece}
            type="button"
            onClick={() => add(piece)}
            className="cursor-pointer rounded-md bg-foreground/6 px-2 py-1 text-[0.8125rem] outline-none hover:bg-foreground/10 focus-visible:ring-3 focus-visible:ring-ring/50"
          >
            {t.details.pieces[piece]}
          </button>
        ))}
      </div>
      {value && (
        <p className="truncate text-[0.8125rem] text-muted-foreground" title={example}>
          {example}
        </p>
      )}
    </div>
  );
}
