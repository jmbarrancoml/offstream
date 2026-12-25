"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { cn } from "@/lib/utils";
import { t } from "@/text/text";

export type ToastOptions = {
  /** A second line with the detail. */
  text?: string;
  /** "error" stays until someone closes it. */
  kind?: "message" | "success" | "error";
  /** A button in the message. The message closes after it runs. */
  action?: { label: string; onClick: () => void };
  /** Milliseconds on screen. By default, 5 seconds, or 8 with an action. */
  wait?: number;
};
type Toast = ToastOptions & { id: number; title: string };

let toasts: Toast[] = [];
let count = 0;
const listeners = new Set<() => void>();
const none: Toast[] = [];

function update(next: Toast[]) {
  toasts = next;
  listeners.forEach((listen) => listen());
}

/** Shows a message: `toast("Invoice sent", { action: { label: "Undo", onClick: undo } })`. Returns a function that closes it. */
export function toast(title: string, options: ToastOptions = {}) {
  const id = ++count;
  update([...toasts, { ...options, id, title }]);
  return () => update(toasts.filter((one) => one.id !== id));
}

/** Put one in your layout. */
export function Toaster({ className }: { className?: string }) {
  const list = useSyncExternalStore(
    (listen) => {
      listeners.add(listen);
      return () => listeners.delete(listen);
    },
    () => toasts,
    () => none,
  );
  const [held, setHeld] = useState(false);
  const box = useRef<HTMLElement>(null);

  // Opening it again puts it over a dialog that opened later.
  useEffect(() => {
    if (!list.length) return;
    box.current?.hidePopover();
    box.current?.showPopover();
  }, [list.length]);

  return (
    <section
      ref={box}
      popover="manual"
      aria-label={t.parts.messages}
      onPointerEnter={() => setHeld(true)}
      onPointerLeave={() => setHeld(false)}
      onFocus={() => setHeld(true)}
      onBlur={() => setHeld(false)}
      // Safari stretches a popover that is a grid, or that keeps its own height, to the whole screen.
      className={cn("fixed inset-auto right-4 bottom-4 m-0 h-auto w-[min(22rem,calc(100vw-2rem))] flex-col gap-2 overflow-visible bg-transparent p-0 open:flex max-sm:right-auto max-sm:left-1/2 max-sm:w-[calc(100vw-1.5rem)] max-sm:-translate-x-1/2", className)}
    >
      {list.map((one) => (
        <Item key={one.id} toast={one} held={held} />
      ))}
    </section>
  );
}

function Item({ toast: { id, title, text, kind = "message", action, wait = action ? 8000 : 5000 }, held }: { toast: Toast; held: boolean }) {
  const [leaving, setLeaving] = useState(false);
  const left = useRef(wait);

  // The clock stops while you point at the messages, and starts again with the time that was left.
  useEffect(() => {
    if (held || leaving || kind === "error") return;
    const from = performance.now();
    const timer = window.setTimeout(() => setLeaving(true), left.current);
    return () => {
      window.clearTimeout(timer);
      left.current = Math.max(1500, left.current - (performance.now() - from));
    };
  }, [held, leaving, kind]);

  useEffect(() => {
    if (!leaving) return;
    const timer = window.setTimeout(() => update(toasts.filter((one) => one.id !== id)), 160);
    return () => window.clearTimeout(timer);
  }, [leaving, id]);

  return (
    <div
      role={kind === "error" ? "alert" : "status"}
      className={cn(
        "flex items-center gap-3 rounded-xl border bg-popover py-2.5 pr-2 pl-3.5 text-sm text-popover-foreground shadow-lg transition-[opacity,translate] duration-160 starting:opacity-0 motion-safe:starting:translate-y-3",
        leaving && "opacity-0 motion-safe:translate-y-1",
      )}
    >
      {kind !== "message" && (
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" className={cn("size-4 shrink-0", kind === "error" ? "text-destructive" : "text-green-700 dark:text-green-400")} aria-hidden>
          <circle cx="8" cy="8" r="6.25" />
          <path d={kind === "error" ? "M8 5v3.5M8 11v.01" : "m5.5 8 2 2 3-3.5"} />
        </svg>
      )}
      <div className="min-w-0 flex-1">
        <p className="font-medium">{title}</p>
        {text && <p className="text-[13px] leading-snug text-muted-foreground">{text}</p>}
      </div>
      {action && (
        <button
          type="button"
          onClick={() => {
            action.onClick();
            setLeaving(true);
          }}
          className="h-8 shrink-0 cursor-pointer rounded-lg bg-secondary px-3 text-[13px] font-medium text-secondary-foreground outline-none hover:bg-secondary/70 focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:h-11"
        >
          {action.label}
        </button>
      )}
      <button
        type="button"
        aria-label={t.player.close}
        onClick={() => setLeaving(true)}
        className="grid size-8 shrink-0 cursor-pointer place-items-center rounded-lg text-muted-foreground outline-none hover:bg-accent hover:text-accent-foreground focus-visible:ring-3 focus-visible:ring-ring/50 pointer-coarse:size-11"
      >
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" className="size-4" aria-hidden>
          <path d="m4 4 8 8M12 4l-8 8" />
        </svg>
      </button>
    </div>
  );
}
