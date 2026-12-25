/** The field in the toolbar has the keyboard most of the time, so its focus is a thin ring. */
export const toolbarField = "h-10 rounded-xl has-[input:focus-visible]:border-foreground/45 has-[input:focus-visible]:ring-ring/10 [&_input::-webkit-search-cancel-button]:hidden";

/** The top of each screen. You can move the window by it. */
export function Toolbar({ children }: { children: React.ReactNode }) {
  return (
    <header data-tauri-drag-region className="flex h-16 shrink-0 items-center px-6">
      <div data-tauri-drag-region className="mx-auto flex w-full max-w-3xl items-center gap-2">
        {children}
      </div>
    </header>
  );
}
