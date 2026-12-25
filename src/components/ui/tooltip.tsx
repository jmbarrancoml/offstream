"use client";

import { cloneElement, useEffect, useId, useRef } from "react";
import { cn } from "@/lib/utils";

type Target = React.ComponentProps<"button">;

type TooltipProps = {
  text: string;
  /** The keys that do the same, like "⌘K". */
  shortcut?: string;
  side?: "top" | "bottom" | "left" | "right";
  /** One button or link. If it has no text of its own, the tooltip gives it its name. */
  children: React.ReactElement<Target>;
  className?: string;
};

const areas = {
  top: "[position-area:top]",
  bottom: "[position-area:bottom]",
  left: "[position-area:left]",
  right: "[position-area:right]",
};

let lastHidden = 0;

export function Tooltip({ text, shortcut, side = "top", children, className }: TooltipProps) {
  const id = useId();
  const tip = useRef<HTMLSpanElement>(null);
  const timer = useRef(0);
  const { props } = children;
  const named = typeof props.children === "string" || props["aria-label"] !== undefined;

  function later(wait: number, run: () => void) {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(run, wait);
  }
  function show(wait: number) {
    later(wait, () => tip.current?.showPopover());
  }
  function hide(wait = 0) {
    if (tip.current?.matches(":popover-open")) lastHidden = performance.now();
    later(wait, () => tip.current?.hidePopover());
  }
  useEffect(() => () => window.clearTimeout(timer.current), []);

  return (
    <>
      {cloneElement(children, {
        "aria-label": named ? props["aria-label"] : text,
        "aria-describedby": named ? id : undefined,
        style: { ...props.style, anchorName: `--${id}` } as React.CSSProperties,
        onPointerEnter: (event) => {
          props.onPointerEnter?.(event);
          // Going from one button to the next, the second one doesn't make you wait.
          if (event.pointerType === "mouse") show(performance.now() - lastHidden < 300 ? 0 : 500);
        },
        onPointerLeave: (event) => {
          props.onPointerLeave?.(event);
          hide(100);
        },
        onPointerDown: (event) => {
          props.onPointerDown?.(event);
          hide();
        },
        onFocus: (event) => {
          props.onFocus?.(event);
          if (event.currentTarget.matches(":focus-visible")) show(0);
        },
        onBlur: (event) => {
          props.onBlur?.(event);
          hide();
        },
        onKeyDown: (event) => {
          props.onKeyDown?.(event);
          if (event.key === "Escape") hide();
        },
      })}
      <span
        ref={tip}
        id={id}
        popover="manual"
        role="tooltip"
        onPointerEnter={() => window.clearTimeout(timer.current)}
        onPointerLeave={() => hide(100)}
        style={{ positionAnchor: `--${id}` } as React.CSSProperties}
        className={cn(
          "fixed inset-auto m-1.5 max-w-64 rounded-md bg-foreground px-2 py-1 text-xs font-medium text-pretty text-background [position-try-fallbacks:flip-block,flip-inline]",
          "opacity-0 transition-[opacity,display,overlay] duration-100 transition-discrete open:opacity-100 starting:open:opacity-0",
          areas[side],
          className,
        )}
      >
        {text}
        {shortcut && <span className="pl-2 opacity-65">{shortcut}</span>}
      </span>
    </>
  );
}
