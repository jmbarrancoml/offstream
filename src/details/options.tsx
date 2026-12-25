import { Check, Copy, ExternalLink, Plus, Search, X } from "lucide-react";
import { useEffect, useState } from "react";
import { FilePlace } from "@/components/file-place";
import { PickList } from "@/components/pick-list";
import { TemplateField } from "@/components/template-field";
import { toast } from "@/components/ui/toast";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Segmented } from "@/components/ui/segmented";
import { Select } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tooltip } from "@/components/ui/tooltip";
import { core } from "@/core/core";
import type { Choice, Clip, Extra, List, Picture, Place, Plan, Probe, Shape, SoundFormat, Tags, Target } from "@/core/types";
import { bytes, clock, parseClock } from "@/lib/format";
import { frameAt } from "@/lib/frames";
import { copyText } from "@/lib/here";
import { mineFirst, soundLanguages } from "@/lib/languages";
import { search } from "@/lib/search";
import { choose, closeOptions, openOptions, useApp, type Tab } from "@/state";
import { languageName, t } from "@/text/text";

type PartProps = { probe: Probe; choice: Choice; plan: Plan; list: List | null; change: (patch: Partial<Choice>) => void };

const parts: Record<Tab, (props: PartProps) => React.ReactNode> = { picture: PicturePart, sound: SoundPart, text: TextPart, clip: ClipPart, file: FilePart };

/** Turns `{ mp4: "MP4" }` into the options of a segmented control or a list. */
export function optionsOf<T extends string>(names: Record<T, string>, hints?: Record<T, string>) {
  return (Object.keys(names) as T[]).map((value) => ({ value, label: names[value], hint: hints?.[value] }));
}

/** The panel on the right, with the options that aren't in the sentence. */
export function Options() {
  const open = useApp((state) => state.open);
  const draft = useApp((state) => state.drafts.find((one) => one.id === state.open?.id));
  const here = open !== null;

  // The focus can be outside the panel, so Escape is handled for the whole window.
  useEffect(() => {
    if (!here) return;
    const close = (event: KeyboardEvent) => {
      // If a menu or a dialog is open, Escape closes that first.
      if (event.key === "Escape" && !document.querySelector("[popover=auto]:popover-open, dialog[open]")) closeOptions();
    };
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [here]);

  if (!open || !draft?.probe || !draft.choice || !draft.plan) return null;
  const Part = parts[open.tab];

  return (
    <aside
      aria-label={t.details.title}
      className="absolute inset-y-0 right-0 z-10 flex w-full flex-col bg-side shadow-2xl sm:w-85 sm:border-l lg:static lg:shadow-none"
    >
      <header data-tauri-drag-region className="flex h-16 shrink-0 items-center justify-between pr-3 pl-5">
        <h2 className="font-medium">{t.details.title}</h2>
        <Tooltip text={t.details.close} shortcut="Esc" side="bottom">
          <Button variant="ghost" size="icon" onClick={closeOptions} className="size-8 text-muted-foreground">
            <X />
          </Button>
        </Tooltip>
      </header>
      <div className="px-4">
        <Segmented size="sm" label={t.details.title} options={optionsOf(t.details.tabs)} value={open.tab} onChange={(tab) => openOptions(open.id, tab as Tab)} className="w-full bg-foreground/6 [&_label]:px-1" />
      </div>
      <div className="flex min-h-0 flex-1 flex-col gap-6 overflow-y-auto px-5 pt-5 pb-8">
        <Part key={open.id} probe={draft.probe} choice={draft.choice} plan={draft.plan} list={draft.list} change={(patch) => void choose(open.id, patch)} />
      </div>
    </aside>
  );
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="flex flex-col gap-2">
      <h3 className="font-medium">{title}</h3>
      {children}
      {hint && <p className="text-[0.8125rem] leading-snug text-muted-foreground">{hint}</p>}
    </section>
  );
}

type RowOfProps<T extends string> = { label: string; names: Record<T, string>; value: T; onChange: (value: T) => void; only?: (value: T) => boolean };

/** A title with a row of short answers below. */
function RowOf<T extends string>({ label, names, value, onChange, only = () => true }: RowOfProps<T>) {
  return (
    <Section title={label}>
      <Segmented size="sm" label={label} options={optionsOf(names).filter((one) => only(one.value) || one.value === value)} value={value} onChange={(next) => onChange(next as T)} className="w-full bg-foreground/6 [&_label]:px-1" />
    </Section>
  );
}

/** Adds a value to a list, or removes it. */
const toggled = <T,>(list: T[], value: T, on: boolean) => (on ? [...list, value] : list.filter((one) => one !== value));

const codecs: Record<Picture["codec"], string> = { h264: "H.264", h265: "H.265", av1: "AV1", vp9: "VP9", other: "" };
const version = ({ height, fps, hdr, codec }: Picture) => `${height ? t.quality.of(height, fps, hdr) : ""} ${codecs[codec]}`.trim();

function PicturePart({ probe, choice, plan, list, change }: PartProps) {
  if (choice.take === "sound") return <p className="text-muted-foreground">{t.details.noPicture}</p>;
  if (choice.take === "extras") return <p className="text-muted-foreground">{t.details.noPictureExtras}</p>;
  return (
    <>
      <Section title={t.details.prefer}>
        <PickList label={t.details.prefer} options={optionsOf(t.details.preferItem)} value={choice.prefer} onChange={(prefer) => change({ prefer, format: null })} />
      </Section>
      <Section title={t.details.target}>
        <PickList label={t.details.target} options={optionsOf<Target>(t.details.targetItem, t.details.targetHint)} value={choice.target} onChange={(target) => change({ target })} />
      </Section>
      <RowOf<Shape> label={t.details.shape} names={t.details.shapeItem} value={choice.shape} onChange={(shape) => change({ shape })} />
      {choice.target === "none" && (
        <RowOf label={t.details.container} names={t.details.containerItem} value={choice.container} only={(value) => plan.containers.includes(value)} onChange={(container) => change({ container })} />
      )}
      {!list && probe.pictures.length > 0 && (
        <Section title={t.details.formats}>
          <PickList
            label={t.details.formats}
            value={choice.format ?? ""}
            onChange={(format) => change({ format: format || null })}
            options={[
              { value: "", label: t.details.formatsAuto, hint: plan.picture && !choice.format ? version(plan.picture) : undefined },
              ...probe.pictures.map((picture) => ({
                value: picture.format,
                label: `${version(picture)} ${picture.ext.toUpperCase()}`.trim(),
                hint: picture.bytes ? bytes(picture.bytes) : undefined,
              })),
            ]}
          />
        </Section>
      )}
    </>
  );
}

const tempos = [0.5, 0.75, 1, 1.25, 1.5, 2];

function SoundPart({ probe, choice, list, change }: PartProps) {
  const languages = soundLanguages(probe);
  const chosen = choice.languages.length ? choice.languages : languages.filter((one) => one.original).map((one) => one.language);
  return (
    <>
      {!list && (
        <Section title={t.details.languages} hint={languages.length > 1 ? t.details.languagesHint : undefined}>
          {languages.length > 1 ? (
            <div>
              {languages.map(({ language, original }) => (
                <Checkbox
                  key={language}
                  label={original ? t.sound.originalItem(languageName(language)) : languageName(language)}
                  checked={chosen.includes(language)}
                  disabled={chosen.length === 1 && chosen[0] === language}
                  onChange={(event) => {
                    const next = toggled(chosen, language, event.target.checked);
                    // An empty list means only the original.
                    change({ languages: next.length === 1 && languages[0].language === next[0] ? [] : (next as string[]) });
                  }}
                />
              ))}
            </div>
          ) : (
            <p className="text-muted-foreground">{t.details.oneLanguage}</p>
          )}
        </Section>
      )}
      <Section title={t.details.soundFormat}>
        <PickList
          label={t.details.soundFormat}
          options={optionsOf<SoundFormat>(t.soundFormat.item, t.soundFormat.hint)}
          value={choice.soundFormat}
          onChange={(soundFormat) => change({ soundFormat })}
        />
      </Section>
      <TagsSection probe={probe} choice={choice} list={list} change={change} />
      <div className="flex flex-col gap-1">
        <Switch label={t.details.squareCover} checked={choice.squareCover} onChange={(event) => change({ squareCover: event.target.checked })} />
        <Switch label={t.details.even} checked={choice.even} onChange={(event) => change({ even: event.target.checked })} />
        <Switch label={t.details.noSilence} checked={choice.noSilence} onChange={(event) => change({ noSilence: event.target.checked })} />
        <div className="flex items-center justify-between py-1.5">
          <span className="font-medium">{t.details.tempo}</span>
          <Select aria-label={t.details.tempo} value={String(choice.tempo)} onChange={(event) => change({ tempo: Number(event.target.value) })} className="w-24">
            {tempos.map((tempo) => (
              <option key={tempo} value={tempo}>
                {tempo.toLocaleString(t.locale)}×
              </option>
            ))}
          </Select>
        </div>
      </div>
    </>
  );
}

function TagsSection({ probe, choice, list, change }: Omit<PartProps, "plan">) {
  const [busy, setBusy] = useState(false);
  const { tags } = choice;
  // The tags that the file gets if you leave them empty.
  const own: Partial<Tags> = list ? {} : { title: probe.title, artist: probe.author ?? "", year: probe.published?.slice(0, 4) ?? "" };
  // In a list, each video keeps its own title.
  const keys = (Object.keys(t.details.tag) as (keyof Tags)[]).filter((key) => !list || key !== "title");

  async function find() {
    setBusy(true);
    try {
      const found = await core.findTags(tags.title || probe.title, tags.artist);
      if (found) change({ tags: found });
      else toast(t.details.noTags);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Section title={t.details.tags}>
      {keys.map((key) => (
        <label key={key} className="grid grid-cols-[4.5rem_1fr] items-center text-[0.8125rem]">
          {t.details.tag[key]}
          <Input value={tags[key]} placeholder={own[key]} onChange={(event) => change({ tags: { ...tags, [key]: event.target.value } })} className="h-8" />
        </label>
      ))}
      {!list && (
        <Button variant="outline" size="sm" loading={busy} onClick={() => void find()} className="mt-1 self-start">
          <Search />
          {t.details.findTags}
        </Button>
      )}
    </Section>
  );
}

function TextPart({ probe, choice, list, change }: PartProps) {
  const [query, setQuery] = useState("");
  const burns = useApp((state) => state.engine?.burns);
  const chosen = choice.subtitles?.languages ?? [];
  const place = choice.subtitles?.place ?? "inside";
  const found = search(mineFirst(probe.subtitles), query, ({ language, name }) => `${languageName(language)} ${name} ${language}`);
  // The transcript and the lyrics need subtitles. A list always offers them, because the app hasn't read its videos yet.
  const texts = probe.subtitles.length > 0 || list !== null;
  const extras = (Object.keys(t.details.extraItem) as Extra[]).filter((extra) => texts || (extra !== "transcript" && extra !== "lyrics"));

  return (
    <>
      <Section title={t.details.extras}>
        <div>
          {extras.map((extra) => (
            <Checkbox key={extra} label={t.details.extraItem[extra]} checked={choice.extras.includes(extra)} onChange={(event) => change({ extras: toggled(choice.extras, extra, event.target.checked) })} />
          ))}
        </div>
      </Section>
      {texts && (
        <RowOf<Place> label={t.details.place} names={t.details.placeItem} value={place} only={(value) => value !== "burned" || !!burns} onChange={(value) => change({ subtitles: { languages: chosen, place: value } })} />
      )}
      {!list && !probe.subtitles.length && <p className="text-muted-foreground">{t.details.subtitlesNone}</p>}
      {probe.subtitles.length > 0 && (
        <>
          <Input aria-label={t.details.subtitlesSearch} placeholder={t.details.subtitlesSearch} value={query} onChange={(event) => setQuery(event.target.value)} className="shrink-0" />
          {[
            { title: t.details.written, list: found.filter((one) => !one.automatic) },
            { title: t.details.automatic, list: found.filter((one) => one.automatic) },
          ].map(
            ({ title, list }) =>
              list.length > 0 && (
                <Section key={title} title={title}>
                  <div>
                    {list.map(({ language }) => (
                      <Checkbox
                        key={language}
                        label={languageName(language)}
                        checked={chosen.includes(language)}
                        onChange={(event) => {
                          const languages = toggled(chosen, language, event.target.checked);
                          change({ subtitles: languages.length ? { languages, place } : null });
                        }}
                      />
                    ))}
                  </div>
                </Section>
              ),
          )}
        </>
      )}
    </>
  );
}

function ClipPart({ probe, choice, list, change }: PartProps) {
  const { duration, chapters } = probe;
  return (
    <>
      {!list && duration !== null && <ClipsSection probe={probe} duration={duration} choice={choice} change={change} />}
      {chapters.length > 1 && (
        <Section title={t.details.chapters}>
          <div>
            {chapters.map(({ title, from, to }, at) => (
              <Checkbox
                key={at}
                label={title}
                hint={clock(from)}
                checked={choice.clips.some((clip) => clip.from === from && clip.to === to)}
                onChange={(event) => {
                  const others = choice.clips.filter((clip) => clip.from !== from || clip.to !== to);
                  change({ split: false, clips: event.target.checked ? [...others, { from, to }].sort((a, b) => a.from - b.from) : others });
                }}
              />
            ))}
          </div>
        </Section>
      )}
      {(chapters.length > 1 || list) && !choice.clips.length && <Switch label={t.details.split} checked={choice.split} onChange={(event) => change({ split: event.target.checked })} />}
      <SponsorSection choice={choice} change={change} />
    </>
  );
}

type Sponsor = keyof typeof t.details.sponsorDo;

function SponsorSection({ choice: { mark, cut }, change }: Pick<PartProps, "choice" | "change">) {
  return (
    <Section title={t.details.sponsor} hint={t.details.sponsorHint}>
      {(Object.keys(t.details.sponsorKind) as (keyof typeof t.details.sponsorKind)[]).map((kind) => (
        <div key={kind} className="flex items-center justify-between gap-2">
          <span className="min-w-0 truncate" title={t.details.sponsorKind[kind]}>
            {t.details.sponsorKind[kind]}
          </span>
          <Segmented
            size="sm"
            label={t.details.sponsorKind[kind]}
            options={optionsOf(t.details.sponsorDo)}
            value={cut.includes(kind) ? "cut" : mark.includes(kind) ? "mark" : "keep"}
            onChange={(value) => change({ mark: toggled(mark.filter((one) => one !== kind), kind as string, (value as Sponsor) === "mark"), cut: toggled(cut.filter((one) => one !== kind), kind as string, (value as Sponsor) === "cut") })}
            className="shrink-0 bg-foreground/6 [&_label]:px-1.5"
          />
        </div>
      ))}
    </Section>
  );
}

function ClipsSection({ probe: { strip }, duration, choice, change }: Pick<PartProps, "probe" | "choice" | "change"> & { duration: number }) {
  const { clips } = choice;
  const set = (at: number, clip: Clip | null) => change({ clips: clip ? clips.with(at, clip) : clips.filter((_, i) => i !== at) });

  function add() {
    // A new clip starts where the last one ends.
    const last = clips.at(-1)?.to ?? 0;
    const from = last < duration - 1 ? last : 0;
    change({ split: false, clips: [...clips, { from, to: Math.min(duration, from + Math.max(1, Math.min(30, duration / 4))) }] });
  }

  return (
    <>
      <Section title={t.details.clips}>
        <ul className="flex flex-col gap-3">
          {clips.map((clip, at) => (
            <li key={at} className="relative rounded-lg border bg-background p-3">
              <div className="grid grid-cols-2 gap-3">
                {(["from", "to"] as const).map((end) => (
                  <div key={end} className="flex flex-col gap-1.5">
                    {strip && (
                      <div className="aspect-video overflow-hidden rounded bg-black">
                        <i className="mx-auto block h-full" style={{ width: (72 * strip.width) / strip.height, ...frameAt(strip, duration, clip[end], 72) }} />
                      </div>
                    )}
                    <TimeField label={end === "from" ? t.details.clipFrom : t.details.clipTo} value={clip[end]} duration={duration} valid={(time) => (end === "from" ? time < clip.to : time > clip.from)} onChange={(time) => set(at, { ...clip, [end]: time })} />
                  </div>
                ))}
              </div>
              <Button variant="ghost" size="sm" onClick={() => set(at, null)} className="mt-2 -ml-2 text-muted-foreground">
                {t.details.clipRemove}
              </Button>
            </li>
          ))}
        </ul>
        <Button variant="outline" size="sm" onClick={add} className="self-start">
          <Plus />
          {clips.length ? t.details.clipAdd : t.details.clipFirst}
        </Button>
      </Section>
      <div className="flex flex-col gap-1">
        {clips.length > 1 && <Switch label={t.details.join} checked={choice.join} onChange={(event) => change({ join: event.target.checked })} />}
        <Switch label={t.details.exact} hint={t.details.exactHint} checked={choice.exact} onChange={(event) => change({ exact: event.target.checked })} />
      </div>
    </>
  );
}

type TimeFieldProps = { label: string; value: number; duration: number; valid: (time: number) => boolean; onChange: (time: number) => void };

function TimeField({ label, value, duration, valid, onChange }: TimeFieldProps) {
  const [text, setText] = useState<string | null>(null);
  const time = text === null ? value : parseClock(text);
  const wrong = time === null || time > duration || !valid(time);

  function save() {
    if (!wrong && text !== null) onChange(time);
    setText(null);
  }

  return (
    <label className="flex flex-col gap-1 text-[0.8125rem]">
      {label}
      <Input
        value={text ?? clock(value, true)}
        inputMode="numeric"
        aria-invalid={wrong}
        title={wrong ? t.details.clipBad(clock(duration)) : undefined}
        onChange={(event) => setText(event.target.value)}
        onBlur={save}
        onKeyDown={(event) => event.key === "Enter" && save()}
        className="h-8 tabular-nums"
      />
    </label>
  );
}

function FilePart({ probe, choice, plan, list, change }: PartProps) {
  const [copied, setCopied] = useState(false);
  const [args, setArgs] = useState(() => choice.args.map(quote).join(" "));
  const sample = { title: probe.title, author: probe.author ?? t.details.pieces.author, date: probe.published ?? "2026-01-31", quality: plan.picture ? t.quality.of(plan.picture.height, plan.picture.fps, plan.picture.hdr) : "1080p", site: probe.site, id: probe.id, list: list?.title ?? t.details.pieces.list };

  return (
    <>
      {!list && (
        <Section title={t.details.name}>
          <Input
            aria-label={t.details.name}
            value={choice.name ?? probe.title}
            onChange={(event) => change({ name: event.target.value === probe.title ? null : event.target.value })}
            end={<span className="text-[0.8125rem]">.{plan.out}</span>}
          />
        </Section>
      )}
      {!choice.name && (
        <Section title={t.details.template}>
          <TemplateField value={choice.template} sample={sample} onChange={(template) => change({ template })} />
        </Section>
      )}
      <Switch label={t.details.noEmoji} checked={choice.noEmoji} onChange={(event) => change({ noEmoji: event.target.checked })} />
      <Section title={t.details.folder}>
        <FilePlace value={choice.folder} pick={core.pickFolder} onChange={(folder) => folder && change({ folder })} button={t.details.change} />
      </Section>
      <RowOf label={t.details.sort} names={t.details.sortItem} value={choice.sort} only={(value) => value !== "list" || list !== null} onChange={(sort) => change({ sort })} />
      <RowOf label={t.details.date} names={t.details.dateItem} value={choice.date} onChange={(date) => change({ date })} />
      <RowOf label={t.details.after} names={t.details.afterItem} value={choice.after} onChange={(after) => change({ after })} />
      {core.local && (
        <Section title={t.details.script}>
          <FilePlace value={choice.script} none={t.settings.pluginsNone} pick={core.pickFile} onChange={(script) => change({ script })} clears button={t.settings.chooseFile} />
        </Section>
      )}
      <Switch label={t.details.watched} checked={choice.watched} onChange={(event) => change({ watched: event.target.checked })} />
      {core.local && (
        <Section title={t.details.args}>
          <Input aria-label={t.details.args} placeholder="--write-pages" spellCheck={false} value={args} onChange={(event) => setArgs(event.target.value)} onBlur={() => change({ args: split(args) })} onKeyDown={(event) => event.key === "Enter" && change({ args: split(args) })} />
        </Section>
      )}
      <div className="flex flex-col items-start gap-1">
        <Button variant="ghost" size="sm" onClick={() => void core.openLink(probe.url)} className="-ml-3">
          <ExternalLink />
          {t.details.source}
        </Button>
        <Button
          variant="ghost"
          size="sm"
          onClick={async () => {
            await copyText(plan.command.map(quote).join(" "));
            setCopied(true);
            window.setTimeout(() => setCopied(false), 1600);
          }}
          className="-ml-3"
        >
          {copied ? <Check /> : <Copy />}
          {copied ? t.details.copied : t.details.copyCommand}
        </Button>
      </div>
    </>
  );
}

/** Quotes an argument, so the copied command works in a terminal. */
function quote(argument: string): string {
  return /^[\w@%+=:,./-]+$/.test(argument) ? argument : `'${argument.replaceAll("'", `'\\''`)}'`;
}

/** Splits a text into arguments like a terminal: `--a "b c"` has two. */
function split(line: string): string[] {
  return (line.match(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g) ?? []).map((part) => part.replace(/"([^"]*)"|'([^']*)'/g, (_, double, single) => double ?? single ?? ""));
}
