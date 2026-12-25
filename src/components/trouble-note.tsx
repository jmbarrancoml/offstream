import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Menu, MenuItem } from "@/components/ui/menu";
import { core } from "@/core/core";
import type { Choice, Settings, Trouble } from "@/core/types";
import { go, saveSettings, waitFor } from "@/state";
import { t } from "@/text/text";

export const browsers: { value: Exclude<Settings["browser"], "none">; label: string }[] = [
  { value: "safari", label: "Safari" },
  { value: "chrome", label: "Chrome" },
  { value: "firefox", label: "Firefox" },
  { value: "brave", label: "Brave" },
  { value: "edge", label: "Edge" },
];

const needsSession = new Set<Trouble["kind"]>(["login", "bot", "private", "members", "age", "cookies"]);

type TroubleNoteProps = {
  trouble: Trouble;
  /** The link that failed, for what depends on it. */
  url?: string;
  onRetry: (patch?: Partial<Choice>) => unknown;
  /** The app took the link by another way, and this one isn't needed. */
  onStarted?: () => void;
};

/** What went wrong, in one line, with the button that fixes it. */
export function TroubleNote({ trouble, url, onRetry, onStarted }: TroubleNoteProps) {
  const [busy, setBusy] = useState(false);
  const { kind, detail } = trouble;
  const { title, action } = t.trouble[kind];

  async function fix() {
    if (kind === "region") return go("settings", t.settings.proxy);
    setBusy(true);
    try {
      if (kind === "blocked" || kind === "engine") await core.updateEngine();
      if (kind === "space" || kind === "folder") {
        const folder = await core.pickFolder();
        if (folder) await onRetry({ folder });
      } else if (kind === "upcoming" && url && onStarted) {
        await waitFor(url);
        onStarted();
      } else await onRetry(kind === "format" ? { format: null } : undefined);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-col gap-1.5">
      <p role="alert" className="font-medium text-destructive">
        {title}
      </p>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-1.5">
        {kind === "password" && url && <PasswordField onSave={(password) => void core.unlock(url, password).then(() => onRetry())} />}
        {action && core.local && needsSession.has(kind) && (
          <Menu
            label={action}
            trigger={
              <Button variant="outline" size="sm">
                {action}
              </Button>
            }
          >
            {[...browsers, ...(kind === "cookies" ? [{ value: "none" as const, label: t.noSession }] : [])].map(({ value, label }) => (
              <MenuItem key={value} onSelect={() => void saveSettings({ browser: value }).then(() => onRetry())}>
                {label}
              </MenuItem>
            ))}
          </Menu>
        )}
        {action && !needsSession.has(kind) && (
          // On a phone it can need two lines.
          <Button variant="outline" size="sm" loading={busy} onClick={() => void fix()} className="h-auto min-h-8 max-w-full py-1 whitespace-normal pointer-coarse:h-auto pointer-coarse:min-h-10">
            {action}
          </Button>
        )}
        {detail && (
          <details className="group min-w-0 text-[0.8125rem] text-muted-foreground open:w-full">
            <summary className="cursor-pointer rounded outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50">{t.troubleDetail}</summary>
            <p data-selectable className="mt-1 max-h-32 overflow-y-auto rounded-md bg-muted px-2.5 py-2 font-mono text-xs break-words whitespace-pre-wrap text-foreground">
              {detail}
            </p>
          </details>
        )}
      </div>
    </div>
  );
}

function PasswordField({ onSave }: { onSave: (password: string) => void }) {
  const [password, setPassword] = useState("");
  return (
    <form
      className="flex items-center gap-1.5"
      onSubmit={(event) => {
        event.preventDefault();
        if (password) onSave(password);
      }}
    >
      <Input type="password" autoComplete="off" aria-label={t.draft.password} placeholder={t.draft.password} value={password} onChange={(event) => setPassword(event.target.value)} className="h-8 w-52" />
      <Button type="submit" variant="outline" size="sm">
        {t.draft.unlock}
      </Button>
    </form>
  );
}
