import { Search } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { Toolbar, toolbarField } from "@/components/toolbar";
import { EmptyState } from "@/components/ui/empty-state";
import { Input } from "@/components/ui/input";
import { search } from "@/lib/search";
import { cn } from "@/lib/utils";
import { settingRows, type SettingRow } from "@/screens/settings-rows";
import { useApp } from "@/state";
import { t } from "@/text/text";

export function SettingsScreen() {
  const settings = useApp((state) => state.settings);
  const engine = useApp((state) => state.engine);
  const target = useApp((state) => state.section);
  const [query, setQuery] = useState("");
  const list = useRef<HTMLDivElement>(null);

  // ⌘K can send you to one setting.
  useEffect(() => {
    if (!target) return;
    const row = list.current?.querySelector(`[data-setting="${CSS.escape(target)}"]`);
    row?.scrollIntoView({ block: "center" });
    row?.querySelector<HTMLElement>("input, select, button")?.focus();
  }, [target]);

  if (!settings) return null;
  const found = search(settingRows(settings, engine), query, ({ label, hint, flags, section }) => `${label} ${hint ?? ""} ${flags ?? ""} ${t.settings.sections[section]}`);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <Toolbar>
        <Input
          type="search"
          autoFocus={!target}
          aria-label={t.settings.search}
          placeholder={t.settings.search}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          start={<Search />}
          className={toolbarField}
        />
      </Toolbar>
      <div ref={list} className="min-h-0 flex-1 overflow-y-auto px-6 pb-8">
        <div className="mx-auto flex max-w-3xl flex-col gap-7">
          {(Object.keys(t.settings.sections) as SettingRow["section"][]).map((section) => {
            const rows = found.filter((row) => row.section === section);
            return (
              rows.length > 0 && (
                <section key={section} aria-label={t.settings.sections[section]}>
                  <h2 className="mb-2 px-1 font-medium">{t.settings.sections[section]}</h2>
                  <div className="divide-y rounded-xl border bg-background shadow-xs">
                    {rows.map((row) => (
                      <Row key={row.label} row={row} />
                    ))}
                  </div>
                </section>
              )
            );
          })}
          {!found.length && <EmptyState className="pt-[18vh]" title={t.settings.none(query.trim())} />}
        </div>
      </div>
    </div>
  );
}

function Row({ row: { label, hint, whole, below, control } }: { row: SettingRow }) {
  return (
    <div data-setting={label} className={cn("flex min-h-13 px-4", below ? "flex-col gap-2.5 py-3" : "flex-wrap items-center gap-x-6 gap-y-1.5 py-2")}>
      {!whole && (
        // On a phone, a wide control goes to a line of its own.
        <div className={cn("min-w-0", !below && "flex-[1_1_6rem]")}>
          <p className="font-medium">{label}</p>
          {hint && <p className="truncate text-[0.8125rem] leading-snug text-pretty whitespace-normal text-muted-foreground">{hint}</p>}
        </div>
      )}
      {whole || below ? control : <div className="flex max-w-full min-w-0 shrink-0 justify-end">{control}</div>}
    </div>
  );
}
