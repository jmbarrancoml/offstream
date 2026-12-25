"use client";

import { cloneElement, useId, useState } from "react";
import { cn } from "@/lib/utils";

// The margin keeps it off the edge of the screen.
const areas = {
  start: "mr-2 [position-area:bottom_span-right]",
  center: "mx-2 [position-area:bottom]",
  end: "ml-2 [position-area:bottom_span-left]",
};

type PopoverProps = Omit<React.ComponentProps<"div">, "children" | "popover"> & {
  /** The button that opens it. */
  trigger: React.ReactElement<React.ComponentProps<"button">>;
  /** The edge of the button it lines up with. It moves to the other side when it has no room. */
  align?: "start" | "center" | "end";
  /** The content, or a function that gets `close`. */
  children: React.ReactNode | ((close: () => void) => React.ReactNode);
};

export function Popover({ trigger, align = "start", children, className, onToggle, ...props }: PopoverProps) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const anchor = { anchorName: `--${id}`, positionAnchor: `--${id}` };

  return (
    <>
      {cloneElement(trigger, {
        popoverTarget: id,
        "aria-expanded": open,
        "aria-controls": id,
        style: { ...trigger.props.style, anchorName: anchor.anchorName } as React.CSSProperties,
      })}
      <div
        id={id}
        popover="auto"
        style={{ positionAnchor: anchor.positionAnchor } as React.CSSProperties}
        onToggle={(event) => {
          onToggle?.(event);
          const opened = event.newState === "open";
          setOpen(opened);
          // Safari leaves the focus nowhere, because its buttons don't take it on click.
          if (!opened && document.activeElement === document.body) {
            document.querySelector<HTMLElement>(`[popovertarget="${id}"]`)?.focus({ preventScroll: true });
          }
        }}
        className={cn(
          "fixed inset-auto m-0 my-1.5 w-72 max-w-[calc(100vw-1rem)] rounded-xl border bg-popover p-4 text-sm text-popover-foreground shadow-lg outline-none",
          "[position-try-fallbacks:flip-block,flip-inline,flip-block_flip-inline]",
          "opacity-0 transition-[opacity,scale,display,overlay] duration-120 transition-discrete open:opacity-100 motion-safe:scale-97 motion-safe:open:scale-100 starting:open:opacity-0 motion-safe:starting:open:scale-97",
          areas[align],
          className,
        )}
        {...props}
      >
        {typeof children === "function" ? children(() => document.getElementById(id)?.hidePopover()) : children}
      </div>
    </>
  );
}
