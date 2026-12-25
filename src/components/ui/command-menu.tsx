"use client";

import { useEffect, useId, useRef, useState } from "react";
import { search } from "@/lib/search";
import { cn } from "@/lib/utils";
import { t } from "@/text/text";

export type Command = {
  label: string;
  /** Commands with the same group go together under its name. */
  group?: string;
  /** Other words people may type to find it. */
  keywords?: string;
  /** A second text on the right. */
  hint?: string;
  icon?: React.ReactNode;
  /** Runs after the menu closes. */
  onSelect?: () => void;
  /** Goes to a page. ⌘ and Enter opens it in a new tab. */
  href?: string;
};

type CommandMenuProps = {
  commands: Command[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
  placeholder?: string;
  /** Opens it with ⌘ or Ctrl and this key. Pass null to leave the keyboard alone. */
  hotkey?: string | null;
};

export function CommandMenu({ commands, open, onOpenChange, placeholder = "Search", hotkey = "k" }: CommandMenuProps) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  // The commands with those words in their name come before the ones that have them elsewhere.
  const found = [
    ...new Set([
      ...search(commands, query, ({ label }) => label),
      ...search(commands, query, ({ label, keywords, group }) => `${label} ${keywords ?? ""} ${group ?? ""}`),
    ]),
  ];
  const groups = [...new Set(found.map(({ group }) => group))];
  const ordered = groups.flatMap((group) => found.filter((command) => command.group === group));

  // The field has to be empty before it gets the keyboard, or the first key you press lands after the last search.
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setQuery("");
      setActive(0);
    }
  }

  useEffect(() => {
    if (!open) return dialog.current?.close();
    if (!dialog.current!.open) dialog.current!.showModal();
  }, [open]);

  const change = useRef(onOpenChange);
  change.current = onOpenChange;
  useEffect(() => {
    if (!hotkey) return;
    const listen = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== hotkey || !(event.metaKey || event.ctrlKey) || event.shiftKey || event.altKey) return;
      event.preventDefault();
      change.current(!dialog.current!.open);
    };
    window.addEventListener("keydown", listen);
    return () => window.removeEventListener("keydown", listen);
  }, [hotkey]);

  useEffect(() => {
    list.current?.querySelector("[aria-selected=true]")?.scrollIntoView({ block: "nearest" });
  }, [active, query]);

  function run({ onSelect, href }: Command, newTab: boolean) {
    onOpenChange(false);
    onSelect?.();
    if (href) window.open(href, newTab ? "_blank" : "_self");
  }

  function onKeyDown(event: React.KeyboardEvent) {
    const by = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (by) {
      event.preventDefault();
      setActive((active + by + ordered.length) % Math.max(1, ordered.length));
    }
    if (event.key === "Enter" && ordered[active]) {
      event.preventDefault();
      run(ordered[active], event.metaKey || event.ctrlKey);
    }
  }

  return (
    <dialog
      ref={dialog}
      aria-label={placeholder}
      onClose={() => onOpenChange(false)}
      onPointerDown={(event) => event.target === event.currentTarget && onOpenChange(false)}
      className={cn(
        "fixed mx-auto mt-[min(16dvh,9rem)] mb-0 max-h-[min(26rem,70dvh)] w-[calc(100vw-1.5rem)] max-w-xl flex-col overflow-hidden rounded-2xl border bg-popover p-0 text-sm text-popover-foreground shadow-2xl open:flex",
        "opacity-0 transition-[opacity,scale,display,overlay] duration-120 transition-discrete open:opacity-100 motion-safe:scale-98 motion-safe:open:scale-100 starting:open:opacity-0 motion-safe:starting:open:scale-98 backdrop:bg-black/30",
      )}
    >
      <div className="flex h-12 shrink-0 items-center gap-2.5 border-b px-4">
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" className="size-4 shrink-0 text-muted-foreground" aria-hidden>
          <circle cx="7" cy="7" r="4.5" />
          <path d="m10.5 10.5 3 3" />
        </svg>
        <input
          role="combobox"
          aria-label={placeholder}
          aria-expanded
          aria-controls={`${id}-list`}
          aria-activedescendant={ordered[active] ? `${id}-${active}` : undefined}
          autoComplete="off"
          spellCheck={false}
          placeholder={placeholder}
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={onKeyDown}
          className="h-full min-w-0 flex-1 bg-transparent text-base outline-none placeholder:text-muted-foreground"
        />
      </div>
      <div ref={list} role="listbox" id={`${id}-list`} aria-label={t.parts.results} className="min-h-0 overflow-y-auto overscroll-contain p-1.5">
        {groups.map((group, index) => (
          <div key={group ?? ""} role="group" aria-labelledby={group && `${id}-group-${index}`}>
            {group && (
              <div id={`${id}-group-${index}`} className="px-2.5 pt-2.5 pb-1 text-xs font-medium text-muted-foreground">
                {group}
              </div>
            )}
            {ordered.map(
              (command, at) =>
                command.group === group && (
                  <div
                    key={command.label}
                    id={`${id}-${at}`}
                    role="option"
                    aria-selected={at === active}
                    onPointerMove={() => setActive(at)}
                    onClick={(event) => run(command, event.metaKey || event.ctrlKey)}
                    className="flex cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-2 aria-selected:bg-accent aria-selected:text-accent-foreground pointer-coarse:py-3 [&_svg]:size-4 [&_svg]:shrink-0"
                  >
                    {command.icon}
                    <span className="flex-1 truncate">{command.label}</span>
                    {command.hint && <span className="truncate text-[13px] text-muted-foreground">{command.hint}</span>}
                  </div>
                ),
            )}
          </div>
        ))}
        {!ordered.length && <p className="px-2.5 py-8 text-center text-muted-foreground">{t.parts.none(query.trim())}</p>}
      </div>
    </dialog>
  );
}
