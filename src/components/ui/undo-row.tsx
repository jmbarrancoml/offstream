"use client";

import { useEffect, useRef, useState } from "react";
import { cn } from "@/lib/utils";
import { t } from "@/text/text";

type UndoRowProps = {
  /** The name of the item. Screen readers read it when you remove the row. */
  name: string;
  /** Runs when the time to undo is over. Delete the item here and take it out of your list. */
  onRemove: () => void;
  /** True when someone removes the row and false when they undo it. Use it to update totals at once. */
  onPendingChange?: (pending: boolean) => void;
  /** Milliseconds to undo. The countdown stops while you point at the row or have the keyboard on it. */
  wait?: number;
  /** The icon of the button that removes the row. By default, a cross. */
  icon?: React.ReactNode;
  children: React.ReactNode;
  className?: string;
};

export function UndoRow({ name, onRemove, onPendingChange, wait = 6000, icon, children, className }: UndoRowProps) {
  const [state, setState] = useState<"here" | "pending" | "gone">("here");
  const [held, setHeld] = useState(false);
  const line = useRef<HTMLSpanElement>(null);
  const clock = useRef<Animation | null>(null);
  const unfinished = useRef(false);
  const remove = useRef(onRemove);
  remove.current = onRemove;
  const pending = state === "pending";

  // Someone who removes a row and goes to another page did want it removed.
  useEffect(
    () => () => {
      if (unfinished.current) remove.current();
    },
    [],
  );

  useEffect(() => {
    if (!pending) return;
    const animation = line.current!.animate([{ transform: "scaleX(1)" }, { transform: "scaleX(0)" }], {
      duration: wait,
      fill: "forwards",
    });
    animation.onfinish = () => setState("gone");
    clock.current = animation;
    return () => animation.cancel();
  }, [pending, wait]);

  useEffect(() => {
    if (!pending) return;
    if (held) clock.current?.pause();
    else clock.current?.play();
  }, [pending, held]);

  useEffect(() => {
    if (state !== "gone") return;
    const timer = window.setTimeout(() => {
      unfinished.current = false;
      remove.current();
    }, 200);
    return () => window.clearTimeout(timer);
  }, [state]);

  function toggle() {
    unfinished.current = !pending;
    setState(pending ? "here" : "pending");
    onPendingChange?.(!pending);
  }

  return (
    <div
      inert={state === "gone"}
      className={cn(
        "grid transition-[grid-template-rows,opacity] duration-200",
        state === "gone" ? "grid-rows-[0fr] opacity-0" : "grid-rows-[1fr]",
      )}
    >
      <div className="min-h-0 overflow-hidden">
        <div
          onPointerEnter={() => setHeld(true)}
          onPointerLeave={() => setHeld(false)}
          onFocus={(event) => event.target.matches(":focus-visible") && setHeld(true)}
          onBlur={() => setHeld(false)}
          className={cn("relative flex min-h-12 items-center gap-3 text-sm", className)}
        >
          <div inert={pending} className={cn("min-w-0 flex-1 transition-opacity", pending && "line-through opacity-50")}>
            {children}
          </div>
          {/* One button for both, so Undo appears under the finger that just removed the row. */}
          <button
            type="button"
            onClick={toggle}
            aria-label={pending ? t.parts.undoOf(name) : t.parts.remove(name)}
            className={cn(
              // The icon goes away under the pointer, and WebKit then forgets to say that the pointer left the row.
              "flex h-8 min-w-8 shrink-0 cursor-pointer items-center justify-center rounded-lg text-[13px] font-medium outline-none focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset pointer-coarse:h-11 pointer-coarse:min-w-11 [&_svg]:pointer-events-none",
              pending ? "bg-secondary px-3 text-secondary-foreground hover:bg-secondary/70" : "text-muted-foreground hover:bg-accent hover:text-accent-foreground",
            )}
          >
            {pending ? (
              t.parts.undo
            ) : icon ? (
              icon
            ) : (
              <svg viewBox="0 0 16 16" className="size-4" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden>
                <path d="m4 4 8 8M12 4l-8 8" />
              </svg>
            )}
          </button>
          <span ref={line} aria-hidden className={cn("absolute inset-x-0 bottom-0 h-0.5 origin-left bg-foreground", !pending && "hidden")} />
          <span role="status" className="sr-only">
            {pending ? t.parts.removed(name) : ""}
          </span>
        </div>
      </div>
    </div>
  );
}
