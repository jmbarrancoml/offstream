import { FilePlace } from "@/components/file-place";
import { SavedInput } from "@/components/saved-input";
import { TemplateField } from "@/components/template-field";
import { browsers } from "@/components/trouble-note";
import { Button } from "@/components/ui/button";
import { Segmented } from "@/components/ui/segmented";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { core } from "@/core/core";
import type { Choice, Engine, Settings } from "@/core/types";
import { optionsOf } from "@/details/options";
import { bytes, wait } from "@/lib/format";
import { Accounts, NewNotice, NoticeRow, Remote } from "@/screens/settings-forms";
import { saveSettings } from "@/state";
import { t } from "@/text/text";

export type SettingRow = {
  section: keyof typeof t.settings.sections;
  label: string;
  hint?: string;
  /** Its name in yt-dlp, to find it in the search. */
  flags?: string;
  /** The control has its own label, so the row doesn't show one. */
  whole?: boolean;
  /** The control needs the width of the row, so it goes below the label. */
  below?: boolean;
  control: React.ReactNode;
};

const limits = [500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000, 25_000_000];
const pauses = [5, 15, 30, 60];

type Toggle = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];

/** "a, b" gives ["a", "b"]. */
const words = (text: string) => text.split(",").map((one) => one.trim()).filter(Boolean);

/** The list of settings, for the screen and for the search. */
export function settingRows(settings: Settings, engine: Engine | null): SettingRow[] {
  const set = (patch: Partial<Settings>) => void saveSettings(patch);
  const say = t.settings;

  const onOff = (key: Toggle, label: string, hint?: string) => ({
    label,
    hint,
    whole: true,
    control: <Switch label={label} hint={hint} checked={settings[key]} onChange={(event) => set({ [key]: event.target.checked })} />,
  });

  const pick = <T extends string | number>(label: string, value: T | null, options: { value: T | null; label: string }[], save: (value: T | null) => void, className = "w-40 sm:w-52") => (
    <Select aria-label={label} value={String(options.findIndex((option) => option.value === value))} onChange={(event) => save(options[Number(event.target.value)].value)} className={className}>
      {options.map((option, i) => (
        <option key={i} value={i}>
          {option.label}
        </option>
      ))}
    </Select>
  );

  const place = (value: string | null, none: string, choose: () => Promise<string | null>, save: (value: string | null) => void, clears = true) => (
    <FilePlace value={value} none={none} pick={choose} onChange={save} clears={clears} button={say.chooseFile} className="max-w-96 [&>span]:text-right [&>span]:text-muted-foreground" />
  );

  const hour = (at: 0 | 1) =>
    pick(
      say.hours,
      settings.hours![at],
      Array.from({ length: 24 }, (_, value) => ({ value, label: `${value}:00` })),
      (value) => set({ hours: settings.hours!.with(at, value!) as [number, number] }),
      "w-24",
    );

  // These are about the computer that downloads, and a phone can't change them.
  const atHome = new Set([say.folder, say.offerClipboard, say.browser, say.cookies, say.notify, say.ownYtdlp, say.ownFfmpeg, say.plugins, say.remote, say.menuBar, say.dock, say.atLogin, say.backup]);

  const rows: SettingRow[] = [
    { section: "downloads", label: say.folder, flags: "--paths -P output folder", control: place(settings.folder, "", core.pickFolder, (folder) => folder && set({ folder }), false) },
    {
      section: "downloads",
      label: say.height,
      flags: "--format -f resolution 4K",
      control: pick(
        say.height,
        settings.height,
        [null, 2160, 1440, 1080, 720, 480].map((value) => ({ value, label: value === null ? t.quality.best : `${value}p` })),
        (height) => set({ height }),
      ),
    },
    {
      section: "downloads",
      label: t.details.prefer,
      flags: "--format-sort -S codec H.264 AV1",
      control: pick(t.details.prefer, settings.prefer, optionsOf<Choice["prefer"]>(t.details.preferItem), (prefer) => prefer && set({ prefer })),
    },
    { section: "downloads", flags: "skip quick", ...onOff("quick", say.quick, say.quickHint) },
    {
      section: "downloads",
      label: say.template,
      flags: "--output -o template rename",
      below: true,
      control: (
        <TemplateField
          value={settings.template}
          sample={{ title: "Big Buck Bunny", author: "Blender", date: "2014-11-10", quality: "1080p", site: "YouTube", id: "aqz-KE-bpKQ", list: "Open movies" }}
          onChange={(template) => set({ template })}
        />
      ),
    },
    { section: "downloads", flags: "--replace-in-metadata", ...onOff("noEmoji", say.noEmoji) },
    {
      section: "downloads",
      label: t.details.sort,
      flags: "--output -o subfolder",
      control: pick(t.details.sort, settings.sort, optionsOf<Choice["sort"]>(t.details.sortItem), (sort) => sort && set({ sort })),
    },
    { section: "downloads", label: t.details.date, flags: "--mtime", control: pick(t.details.date, settings.date, optionsOf<Choice["date"]>(t.details.dateItem), (date) => date && set({ date })) },
    { section: "downloads", flags: "clipboard", ...onOff("offerClipboard", say.offerClipboard, say.offerClipboardHint) },

    ...(settings.recipes.length
      ? settings.recipes.map(
          (recipe): SettingRow => ({
            section: "recipes",
            label: recipe.name,
            flags: "preset profile",
            control: (
              <div className="flex min-w-0 items-center gap-2">
                <SavedInput
                  aria-label={`${say.recipeSites}, ${recipe.name}`}
                  title={say.recipeSites}
                  placeholder={say.recipeSitesHint}
                  value={recipe.sites.join(", ")}
                  onSave={(sites) => set({ recipes: settings.recipes.map((one) => (one.id === recipe.id ? { ...one, sites: words(sites) } : one)) })}
                  className="h-8 w-72"
                />
                <Button variant="ghost" size="sm" onClick={() => set({ recipes: settings.recipes.filter((one) => one.id !== recipe.id) })}>
                  {say.recipeRemove}
                </Button>
              </div>
            ),
          }),
        )
      : [{ section: "recipes" as const, label: say.sections.recipes, hint: say.recipesNone, flags: "preset profile", control: null }]),

    {
      section: "schedule",
      label: say.hours,
      flags: "schedule night",
      control: settings.hours ? (
        <div className="flex items-center gap-2">
          {hour(0)}
          {hour(1)}
          <Button variant="ghost" size="sm" onClick={() => set({ hours: null })}>
            {say.hoursAny}
          </Button>
        </div>
      ) : (
        <div className="flex items-center gap-2">
          <span className="text-muted-foreground">{say.hoursAny}</span>
          <Button variant="outline" size="sm" onClick={() => set({ hours: [1, 7] })}>
            {say.hoursOf(1, 7)}
          </Button>
        </div>
      ),
    },
    { section: "schedule", label: say.followEvery, flags: "subscriptions refresh", control: pick(say.followEvery, settings.followEvery, [1, 3, 6, 12, 24].map((value) => ({ value, label: say.everyHours(value) })), (followEvery) => followEvery && set({ followEvery })) },

    {
      section: "network",
      label: say.parallel,
      flags: "concurrent simultaneous",
      control: <Segmented size="sm" label={say.parallel} options={[1, 2, 3, 4, 6].map((n) => ({ value: String(n), label: String(n) }))} value={String(settings.parallel)} onChange={(value) => set({ parallel: Number(value) })} />,
    },
    {
      section: "network",
      label: say.limit,
      flags: "--limit-rate -r bandwidth",
      control: pick(say.limit, settings.limit, [{ value: null, label: say.limitNone }, ...limits.map((value) => ({ value, label: t.jobs.speed(bytes(value)) }))], (limit) => set({ limit })),
    },
    {
      section: "network",
      label: say.pause,
      hint: say.pauseHint,
      flags: "--sleep-interval",
      control: pick(say.pause, settings.pause, [{ value: 0, label: say.pauseNone }, ...pauses.map((value) => ({ value, label: wait(value) }))], (pause) => set({ pause: pause ?? 0 })),
    },
    { section: "network", flags: "nice priority background", ...onOff("lowPriority", say.lowPriority) },
    {
      section: "network",
      label: say.proxy,
      flags: "--proxy --geo-verification-proxy vpn socks5",
      control: <SavedInput aria-label={say.proxy} placeholder={say.proxyHint} value={settings.proxy ?? ""} onSave={(proxy) => set({ proxy: proxy || null })} spellCheck={false} className="h-8 w-72" />,
    },
    ...(settings.proxy
      ? [
          {
            section: "network" as const,
            label: say.proxyUse,
            control: <Segmented size="sm" label={say.proxyUse} options={optionsOf(say.proxyUseItem)} value={settings.proxyUse} onChange={(proxyUse) => set({ proxyUse: proxyUse as Settings["proxyUse"] })} />,
          },
          {
            section: "network" as const,
            label: say.proxySites,
            hint: say.proxySitesHint,
            control: <SavedInput aria-label={say.proxySites} placeholder="bbc.co.uk, zdf.de" value={settings.proxySites.join(", ")} onSave={(sites) => set({ proxySites: words(sites) })} className="h-8 w-72" />,
          },
        ]
      : []),
    { section: "network", label: say.ip, flags: "--force-ipv4 --force-ipv6", control: <Segmented size="sm" label={say.ip} options={optionsOf(say.ipItem)} value={settings.ip} onChange={(ip) => set({ ip: ip as Settings["ip"] })} /> },

    {
      section: "accounts",
      label: say.browser,
      hint: say.browserHint,
      flags: "--cookies-from-browser login sign in",
      control: pick<Settings["browser"]>(say.browser, settings.browser, [{ value: "none", label: say.browserNone }, ...browsers], (browser) => browser && set({ browser })),
    },
    { section: "accounts", label: say.cookies, flags: "--cookies", control: place(settings.cookiesFile, say.cookiesNone, core.pickFile, (cookiesFile) => set({ cookiesFile })) },
    { section: "accounts", label: say.accounts, hint: say.accountsHint, flags: "--username --password login", below: true, control: <Accounts accounts={settings.accounts} onChange={(accounts) => set({ accounts })} /> },
    { section: "accounts", flags: "--netrc", ...onOff("netrc", say.netrc) },

    { section: "notices", flags: "notifications", ...onOff("notify", say.notify) },
    ...settings.notices.map(
      (notice, at): SettingRow => ({
        section: "notices",
        label: say.noticeKind[notice.kind],
        hint: notice.kind === "telegram" ? notice.chat : notice.to,
        control: <NoticeRow notice={notice} onChange={(next) => set({ notices: next ? settings.notices.with(at, next) : settings.notices.filter((_, i) => i !== at) })} />,
      }),
    ),
    { section: "notices", label: say.noticeAdd, flags: "telegram discord ntfy webhook push", below: true, control: <NewNotice onAdd={(notice) => set({ notices: [...settings.notices, notice] })} /> },

    {
      section: "engine",
      label: say.version,
      flags: "--update -U version",
      control: (
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-muted-foreground tabular-nums">{engine?.ytdlp}</span>
          {engine?.previous && (
            <Button variant="ghost" size="sm" onClick={() => void core.previousEngine()}>
              {say.back(engine.previous)}
            </Button>
          )}
          <Button variant="outline" size="sm" loading={engine?.state === "checking"} onClick={() => void core.updateEngine()}>
            {say.update}
          </Button>
        </div>
      ),
    },
    {
      section: "engine",
      label: say.channel,
      hint: say.channelHint,
      flags: "--update-to nightly",
      control: <Segmented size="sm" label={say.channel} options={optionsOf(say.channelItem)} value={settings.channel} onChange={(channel) => set({ channel: channel as Settings["channel"] })} />,
    },
    { section: "engine", label: say.ownYtdlp, flags: "binary path", control: place(settings.ownYtdlp, say.ownNone, core.pickFile, (ownYtdlp) => set({ ownYtdlp })) },
    { section: "engine", label: say.ownFfmpeg, flags: "--ffmpeg-location", control: place(settings.ownFfmpeg, say.ownNone, core.pickFile, (ownFfmpeg) => set({ ownFfmpeg })) },
    { section: "engine", label: say.plugins, hint: say.pluginsHint, flags: "--plugin-dirs po token extractor", control: place(settings.plugins, say.pluginsNone, core.pickFolder, (plugins) => set({ plugins })) },
    { section: "engine", label: say.gallery, flags: "gallery-dl images", control: <span className="text-muted-foreground tabular-nums">{engine?.gallery ? `gallery-dl ${engine.gallery}` : say.galleryNone}</span> },
    {
      section: "engine",
      label: say.log,
      flags: "--verbose debug",
      control: (
        <Button variant="outline" size="sm" onClick={() => void core.exportLog()}>
          {say.chooseFile}
        </Button>
      ),
    },

    { section: "remote", label: say.remote, hint: say.remoteHint, flags: "api phone extension server", whole: true, below: true, control: <Remote remote={settings.remote} onChange={(remote) => set({ remote })} /> },

    {
      section: "look",
      label: say.theme,
      flags: "dark mode",
      control: <Segmented size="sm" label={say.theme} options={optionsOf(say.themeItem)} value={settings.theme} onChange={(theme) => set({ theme: theme as Settings["theme"] })} />,
    },
    {
      section: "look",
      label: say.text,
      flags: "font zoom",
      control: <Segmented size="sm" label={say.text} options={optionsOf(say.textItem)} value={settings.text} onChange={(text) => set({ text: text as Settings["text"] })} />,
    },
    { section: "look", flags: "density", ...onOff("compact", say.compact) },
    {
      section: "look",
      label: say.language,
      flags: "language idioma español",
      control: <Segmented size="sm" label={say.language} options={optionsOf(say.languageItem)} value={settings.language} onChange={(language) => set({ language: language as Settings["language"] })} />,
    },

    { section: "app", flags: "tray", ...onOff("menuBar", say.menuBar) },
    // You can only hide the Dock icon if the menu bar icon is on. Without either, you couldn't open the window again.
    ...(settings.menuBar ? [{ section: "app" as const, ...onOff("dock", say.dock, say.dockHint) }] : []),
    { section: "app", flags: "login startup", ...onOff("atLogin", say.atLogin) },
    { section: "app", flags: "caffeinate sleep", ...onOff("awake", say.awake) },
    { section: "app", label: say.backup, flags: "backup sync", control: place(settings.backup, say.backupNone, core.pickFolder, (backup) => set({ backup })) },
    {
      section: "app",
      label: say.export,
      flags: "backup",
      control: (
        <Button variant="outline" size="sm" onClick={() => void core.exportSettings()}>
          {say.chooseFile}
        </Button>
      ),
    },
    {
      section: "app",
      label: say.import,
      hint: say.importHint,
      flags: "restore",
      control: (
        <Button variant="outline" size="sm" onClick={() => void core.importSettings()}>
          {say.chooseFile}
        </Button>
      ),
    },
    {
      section: "app",
      label: say.reset,
      hint: say.resetHint,
      flags: "defaults",
      control: (
        <Button variant="outline" size="sm" onClick={() => void core.resetSettings()}>
          {say.resetDo}
        </Button>
      ),
    },
  ];
  return core.local ? rows : rows.filter(({ label }) => !atHome.has(label));
}
