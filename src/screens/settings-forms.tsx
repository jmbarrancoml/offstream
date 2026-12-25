import { useEffect, useState } from "react";
import { SavedInput } from "@/components/saved-input";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { toast } from "@/components/ui/toast";
import { core } from "@/core/core";
import type { Notice, Settings } from "@/core/types";
import { copyText } from "@/lib/here";
import { t } from "@/text/text";

type AccountsProps = { accounts: Settings["accounts"]; onChange: (accounts: Settings["accounts"]) => void };

/** The sites where you sign in with a name and a password. */
export function Accounts({ accounts, onChange }: AccountsProps) {
  const [site, setSite] = useState("");
  const [user, setUser] = useState("");
  const [password, setPassword] = useState("");
  const say = t.settings;

  async function add(event: React.FormEvent) {
    event.preventDefault();
    const name = site.trim().replace(/^(https?:\/\/)?(www\.)?/, "").replace(/\/.*$/, "");
    if (!name || !user.trim() || !password) return;
    await core.savePassword(name, password);
    onChange([...accounts.filter((one) => one.site !== name), { site: name, user: user.trim() }]);
    [setSite, setUser, setPassword].forEach((clear) => clear(""));
  }

  return (
    <div className="flex flex-col gap-2">
      {accounts.map((account) => (
        <div key={account.site} className="flex items-center gap-3">
          <span className="w-40 truncate font-medium">{account.site}</span>
          <span className="min-w-0 flex-1 truncate text-muted-foreground">{account.user}</span>
          <Button
            variant="ghost"
            size="sm"
            onClick={() => {
              // An empty password deletes the saved one from the Keychain.
              void core.savePassword(account.site, "");
              onChange(accounts.filter((one) => one.site !== account.site));
            }}
          >
            {say.clear}
          </Button>
        </div>
      ))}
      <form onSubmit={(event) => void add(event)} className="grid grid-cols-2 gap-2 sm:grid-cols-[1fr_1fr_1fr_auto]">
        <Input aria-label={say.accountSite} placeholder={say.accountSite} value={site} onChange={(event) => setSite(event.target.value)} autoComplete="off" className="h-8" />
        <Input aria-label={say.accountUser} placeholder={say.accountUser} value={user} onChange={(event) => setUser(event.target.value)} autoComplete="off" className="h-8" />
        <Input aria-label={say.accountPassword} placeholder={say.accountPassword} type="password" value={password} onChange={(event) => setPassword(event.target.value)} autoComplete="new-password" className="h-8" />
        <Button type="submit" variant="outline" size="sm">
          {say.accountAdd}
        </Button>
      </form>
    </div>
  );
}

export function NoticeRow({ notice, onChange }: { notice: Notice; onChange: (notice: Notice | null) => void }) {
  const [busy, setBusy] = useState(false);
  const say = t.settings;

  async function tryIt() {
    setBusy(true);
    try {
      await core.testNotice(notice);
      toast(say.noticeWorks);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Switch label={say.noticeGrouped} checked={notice.grouped} onChange={(event) => onChange({ ...notice, grouped: event.target.checked })} />
      <Button variant="ghost" size="sm" loading={busy} onClick={() => void tryIt()}>
        {say.noticeTest}
      </Button>
      <Button variant="ghost" size="sm" onClick={() => onChange(null)}>
        {say.clear}
      </Button>
    </div>
  );
}

export function NewNotice({ onAdd }: { onAdd: (notice: Notice) => void }) {
  const [kind, setKind] = useState<Notice["kind"]>("ntfy");
  const [to, setTo] = useState("");
  const [chat, setChat] = useState("");
  const say = t.settings;

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (!to.trim() || (kind === "telegram" && !chat.trim())) return;
        onAdd({ kind, to: to.trim(), chat: chat.trim(), grouped: true });
        setTo("");
        setChat("");
      }}
      className="grid grid-cols-[8rem_1fr] gap-2 sm:flex"
    >
      <Select aria-label={say.noticeAdd} value={kind} onChange={(event) => setKind(event.target.value as Notice["kind"])} className="w-32 shrink-0">
        {(Object.keys(say.noticeKind) as Notice["kind"][]).map((one) => (
          <option key={one} value={one}>
            {say.noticeKind[one]}
          </option>
        ))}
      </Select>
      <Input aria-label={say.noticeTo[kind]} placeholder={say.noticeTo[kind]} type={kind === "telegram" ? "password" : "text"} autoComplete="off" value={to} onChange={(event) => setTo(event.target.value)} />
      {kind === "telegram" && <Input aria-label={say.noticeChat} placeholder={say.noticeChat} value={chat} onChange={(event) => setChat(event.target.value)} />}
      <Button type="submit" variant="outline">
        {say.accountAdd}
      </Button>
    </form>
  );
}

type RemoteProps = { remote: Settings["remote"]; onChange: (remote: Settings["remote"]) => void };

/** The settings of the page for the phone and the browser. */
export function Remote({ remote, onChange }: RemoteProps) {
  const [address, setAddress] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const say = t.settings;

  useEffect(() => {
    let here = true;
    const tell = (found: string | null, failed: boolean) => {
      if (!here) return;
      setAddress(found);
      setBusy(failed);
    };
    core.remoteAddress().then(
      (found) => tell(found, false),
      () => tell(null, true),
    );
    return () => {
      here = false;
    };
  }, [remote]);

  return (
    <div className="flex flex-col gap-2">
      <Switch label={say.remote} hint={say.remoteHint} checked={remote.on} onChange={(event) => onChange({ ...remote, on: event.target.checked })} />
      {remote.on && (
        <>
          <Switch label={say.remoteNetwork} hint={say.remoteNetworkHint} checked={remote.network} onChange={(event) => onChange({ ...remote, network: event.target.checked })} />
          <div className="flex items-center justify-between gap-3">
            <span className="font-medium">{say.remotePort}</span>
            <SavedInput
              aria-label={say.remotePort}
              inputMode="numeric"
              value={String(remote.port)}
              onSave={(text) => {
                const port = Number(text);
                if (Number.isInteger(port) && port >= 1024 && port <= 65535) onChange({ ...remote, port });
              }}
              className="h-8 w-24"
            />
          </div>
          {busy && (
            <p role="alert" className="text-destructive">
              {say.remoteBusy}
            </p>
          )}
          {address && (
            <div className="flex items-center gap-2">
              <span className="font-medium">{say.remoteAddress}</span>
              <span data-selectable className="min-w-0 flex-1 truncate text-right text-muted-foreground">
                {address}
              </span>
              <Button variant="outline" size="sm" onClick={() => void copyText(address)}>
                {say.remoteCopy}
              </Button>
              <Button variant="ghost" size="sm" title={say.remoteKeyHint} onClick={() => onChange({ ...remote, key: "" })}>
                {say.remoteKey}
              </Button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
