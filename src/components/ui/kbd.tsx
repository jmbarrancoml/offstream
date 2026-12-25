"use client";

import { useSyncExternalStore } from "react";
import { cn } from "@/lib/utils";

const mac: Record<string, string> = { mod: "⌘", shift: "⇧", alt: "⌥", ctrl: "⌃" };
const other: Record<string, string> = { mod: "Ctrl", shift: "Shift", alt: "Alt", ctrl: "Ctrl" };
const both: Record<string, string> = { enter: "↵", esc: "Esc", up: "↑", down: "↓", left: "←", right: "→", tab: "Tab", backspace: "⌫" };

type KbdProps = {
  /** The keys with a plus between them: "mod+k" shows ⌘ K on a Mac and Ctrl K elsewhere. */
  keys: string;
  className?: string;
};

export function Kbd({ keys, className }: KbdProps) {
  const isMac = useSyncExternalStore(
    () => () => {},
    () => /Mac|iPhone|iPad/.test(navigator.userAgent),
    () => true,
  );
  const names = { ...both, ...(isMac ? mac : other) };
  return (
    <kbd className={cn("inline-flex gap-0.5 font-sans text-xs font-medium text-muted-foreground", className)}>
      {keys.split("+").map((key) => (
        <kbd key={key} className="inline-grid h-5 min-w-5 place-items-center rounded-[5px] border bg-background px-1 font-[inherit] shadow-[0_1px_0_var(--border)]">
          {names[key] ?? key.toUpperCase()}
        </kbd>
      ))}
    </kbd>
  );
}
