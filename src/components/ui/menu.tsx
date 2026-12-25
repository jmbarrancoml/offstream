"use client";

import { cloneElement, useRef } from "react";
import { Popover } from "@/components/ui/popover";
import { cn } from "@/lib/utils";

type MenuProps = {
  /** The button that opens the menu. */
  trigger: React.ReactElement<React.ComponentProps<"button">>;
  /** Screen readers read it when the menu opens. */
  label: string;
  align?: "start" | "center" | "end";
  children: React.ReactNode;
  className?: string;
};

export function Menu({ trigger, label, align, children, className }: MenuProps) {
  const list = useRef<HTMLDivElement>(null);
  const withKeys = useRef(false);
  const typed = useRef({ text: "", at: 0 });
  const items = () => Array.from(list.current!.querySelectorAll<HTMLElement>("[role^=menuitem]:not([aria-disabled=true])"));

  function onKeyDown(event: React.KeyboardEvent) {
    const all = items();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const to = {
      ArrowDown: (at + 1) % all.length,
      ArrowUp: (Math.max(at, 0) - 1 + all.length) % all.length,
      Home: 0,
      End: all.length - 1,
    }[event.key];
    if (to !== undefined) {
      event.preventDefault();
      all[to]?.focus();
    } else if (event.key === "Tab") {
      list.current?.hidePopover();
    } else if (event.key.length === 1 && event.key !== " " && !event.metaKey && !event.ctrlKey && !event.altKey) {
      // Typing "du" goes to Duplicate.
      const fresh = event.timeStamp - typed.current.at > 600;
      typed.current = { text: (fresh ? "" : typed.current.text) + event.key.toLowerCase(), at: event.timeStamp };
      all.find((item) => item.innerText.trim().toLowerCase().startsWith(typed.current.text))?.focus();
    }
  }

  return (
    <Popover
      ref={list}
      role="menu"
      aria-label={label}
      tabIndex={-1}
      align={align}
      onKeyDown={onKeyDown}
      onToggle={(event) => {
        if (event.newState === "open") (withKeys.current ? items()[0] : list.current)?.focus();
      }}
      className={cn("w-auto min-w-48 rounded-xl p-1", className)}
      trigger={cloneElement(trigger, {
        "aria-haspopup": "menu",
        onClick: (event) => {
          withKeys.current = event.detail === 0;
          trigger.props.onClick?.(event);
        },
        onKeyDown: (event) => {
          trigger.props.onKeyDown?.(event);
          if (event.key !== "ArrowDown") return;
          event.preventDefault();
          withKeys.current = true;
          list.current?.showPopover();
        },
      })}
    >
      {children}
    </Popover>
  );
}

type MenuItemProps = {
  onSelect?: () => void;
  /** Turns the item into a link. */
  href?: string;
  icon?: React.ReactNode;
  /** Shown at the end of the line. You still have to listen for the keys. */
  shortcut?: string;
  /** Pass it to get an option that turns on and off. The menu stays open. */
  checked?: boolean;
  /** Pass it to every item when people pick one of them. The menu closes. */
  selected?: boolean;
  destructive?: boolean;
  disabled?: boolean;
  children: React.ReactNode;
};

export function MenuItem({ onSelect, href, icon, shortcut, checked, selected, destructive, disabled, children }: MenuItemProps) {
  const Tag = href ? "a" : "button";
  const option = checked !== undefined;
  const choice = selected !== undefined;
  return (
    <Tag
      {...(href ? { href } : { type: "button" as const })}
      role={option ? "menuitemcheckbox" : choice ? "menuitemradio" : "menuitem"}
      aria-checked={checked ?? selected}
      aria-disabled={disabled || undefined}
      tabIndex={-1}
      onClick={(event: React.MouseEvent<HTMLElement>) => {
        if (disabled) return event.preventDefault();
        onSelect?.();
        if (!option) event.currentTarget.closest<HTMLElement>("[popover]")?.hidePopover();
      }}
      onPointerMove={(event: React.PointerEvent<HTMLElement>) => !disabled && event.currentTarget.focus({ preventScroll: true })}
      onPointerLeave={(event: React.PointerEvent<HTMLElement>) => event.currentTarget.closest<HTMLElement>("[popover]")?.focus()}
      className={cn(
        "flex w-full cursor-pointer items-center gap-2.5 rounded-lg px-2.5 py-1.5 text-left text-sm outline-none focus:bg-accent focus:text-accent-foreground aria-disabled:cursor-default aria-disabled:opacity-45 pointer-coarse:py-2.5 [&_svg]:size-4 [&_svg]:shrink-0",
        destructive && "text-destructive focus:bg-destructive/10 focus:text-destructive",
      )}
    >
      {option || choice ? (
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
          {(checked || selected) && <path d="m3 8 3.5 3.5L13 5" />}
        </svg>
      ) : (
        icon
      )}
      <span className="flex-1">{children}</span>
      {shortcut && <span className="pl-4 text-xs text-muted-foreground">{shortcut}</span>}
    </Tag>
  );
}

export function MenuSeparator() {
  return <div role="separator" className="-mx-1 my-1 h-px bg-border" />;
}
