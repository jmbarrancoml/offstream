import { createContext, Fragment, useContext } from "react";
import { Menu, MenuItem, MenuSeparator } from "@/components/ui/menu";
import { core } from "@/core/core";
import type { Choice, Extra, List, Plan, Probe, Quality, SoundFormat } from "@/core/types";
import { bytes, clock, folderName } from "@/lib/format";
import { likelySubtitles, myLanguages, soundLanguages } from "@/lib/languages";
import { choose, markAll, openOptions, reverse, setFollow, useApp, type Draft, type Tab } from "@/state";
import { languageName, t } from "@/text/text";

type SentenceProps = { draft: Draft; probe: Probe; choice: Choice; plan: Plan; onChooseVideos: () => void };

/** The qualities to offer for a list, whose videos the app hasn't read yet. */
const usualHeights = [2160, 1440, 1080, 720, 480];

/** One sentence that says what the app will download. It only mentions the options that the link has. */
export function Sentence({ draft, probe, choice, plan, onChooseVideos }: SentenceProps) {
  const { id, list } = draft;
  const usual = useApp((state) => state.settings?.folder);
  const change = (patch: Partial<Choice>) => void choose(id, patch);
  const more = (tab: Tab) => openOptions(id, tab);
  const languages = soundLanguages(probe);
  const sound = choice.take === "sound";
  const extras = choice.take === "extras";
  const picture = !sound && !extras && probe.photos === null;

  const words = t.sentence<React.ReactNode>({
    which: list && <Which draft={draft} list={list} onChooseVideos={onChooseVideos} />,
    take: list ? (
      <Word label={t.take.label} text={t.take.many[choice.take]}>
        {(Object.keys(t.take.manyItem) as Choice["take"][]).map((take) => (
          <MenuItem key={take} selected={choice.take === take} onSelect={() => change(taking(take, choice))}>
            {t.take.manyItem[take]}
          </MenuItem>
        ))}
      </Word>
    ) : probe.photos !== null ? (
      t.take.photos(probe.photos)
    ) : (
      <Word label={t.take.label} text={takeText(choice)}>
        <MenuItem selected={choice.take === "video" && !choice.clips.length} onSelect={() => change({ ...taking("video", choice), clips: [] })}>
          {t.take.videoItem}
        </MenuItem>
        <MenuItem selected={sound} onSelect={() => change(taking("sound", choice))}>
          {t.take.soundItem}
        </MenuItem>
        <MenuItem selected={choice.take === "both"} onSelect={() => change(taking("both", choice))}>
          {t.take.bothItem}
        </MenuItem>
        <MenuItem selected={extras} onSelect={() => change(taking("extras", choice))}>
          {t.take.extrasItem}
        </MenuItem>
        {probe.duration !== null && (
          <>
            <MenuSeparator />
            <MenuItem selected={choice.clips.length > 0} onSelect={() => more("clip")}>
              {t.take.clipItem}
            </MenuItem>
          </>
        )}
      </Word>
    ),
    quality:
      picture &&
      (list ? (
        <Word label={t.quality.label} text={choice.height ? `${choice.height}p` : t.quality.bestOf}>
          {[null, ...usualHeights].map((height) => (
            <MenuItem key={height} selected={choice.height === height} onSelect={() => change({ height })}>
              {height ? `${height}p` : t.quality.best}
            </MenuItem>
          ))}
        </Word>
      ) : (
        plan.qualities.length > 0 && (
          <Word label={t.quality.label} text={plan.picture ? t.quality.of(plan.picture.height, plan.picture.fps, plan.picture.hdr) : t.quality.best}>
            {shortList(plan.qualities).map((quality) => (
              <MenuItem
                key={quality.height}
                selected={plan.picture?.height === quality.height}
                shortcut={quality.bytes ? bytes(quality.bytes) : undefined}
                onSelect={() => change({ height: quality.height, format: null })}
              >
                {t.quality.of(quality.height, quality.fps, quality.hdr)}
              </MenuItem>
            ))}
            <MenuSeparator />
            <MenuItem selected={choice.format !== null} onSelect={() => more("picture")}>
              {t.quality.more}
            </MenuItem>
          </Word>
        )
      )),
    format: sound && (
      <Word label={t.soundFormat.label} text={t.soundFormat.name[choice.soundFormat]}>
        {(Object.keys(t.soundFormat.item) as SoundFormat[]).map((format) => (
          <MenuItem key={format} selected={choice.soundFormat === format} shortcut={t.soundFormat.hint[format]} onSelect={() => change({ soundFormat: format })}>
            {t.soundFormat.item[format]}
          </MenuItem>
        ))}
      </Word>
    ),
    start: probe.live === "now" && (
      <Word label={t.start.label} text={choice.fromStart ? t.start.first : t.start.now}>
        <MenuItem selected={!choice.fromStart} onSelect={() => change({ fromStart: false })}>
          {t.start.nowItem}
        </MenuItem>
        <MenuItem selected={choice.fromStart} onSelect={() => change({ fromStart: true })}>
          {t.start.firstItem}
        </MenuItem>
      </Word>
    ),
    sound: languages.length > 1 && !extras && (
      <Word label={t.sound.label} text={soundText(choice)}>
        {languages.slice(0, 6).map(({ language, original }) => (
          <MenuItem
            key={language}
            selected={choice.languages.length ? choice.languages.length === 1 && choice.languages[0] === language : original}
            onSelect={() => change({ languages: original ? [] : [language!] })}
          >
            {original ? t.sound.originalItem(languageName(language)) : languageName(language)}
          </MenuItem>
        ))}
        <MenuSeparator />
        <MenuItem selected={choice.languages.length > 1} onSelect={() => more("sound")}>
          {t.sound.several}
        </MenuItem>
      </Word>
    ),
    // The app doesn't know yet which subtitles the videos of a list have, so it offers your languages.
    subtitles: picture && (list || probe.subtitles.length > 0) && (
      <Word label={t.subtitles.label} text={subtitlesText(choice)}>
        <MenuItem selected={!choice.subtitles} onSelect={() => change({ subtitles: null })}>
          {t.subtitles.noneItem}
        </MenuItem>
        {(list ? myLanguages().map((language) => ({ language, automatic: false })) : likelySubtitles(probe.subtitles, choice.subtitles?.languages ?? [])).map(({ language, automatic }) => (
          <MenuItem
            key={language}
            selected={choice.subtitles?.languages.length === 1 && choice.subtitles.languages[0] === language}
            shortcut={automatic ? t.subtitles.automatic : undefined}
            onSelect={() => change({ subtitles: { languages: [language], place: choice.subtitles?.place ?? "inside" } })}
          >
            {languageName(language)}
          </MenuItem>
        ))}
        {!list && (
          <>
            <MenuSeparator />
            <MenuItem selected={(choice.subtitles?.languages.length ?? 0) > 1} onSelect={() => more("text")}>
              {t.subtitles.more}
            </MenuItem>
          </>
        )}
      </Word>
    ),
    chapters: probe.chapters.length > 1 && !choice.clips.length && !extras && (
      <Word label={t.chapters.label} text={choice.split ? t.chapters.split(probe.chapters.length) : t.chapters.one}>
        <MenuItem selected={!choice.split} onSelect={() => change({ split: false })}>
          {t.chapters.oneItem}
        </MenuItem>
        <MenuItem selected={choice.split} onSelect={() => change({ split: true })}>
          {t.chapters.splitItem(probe.chapters.length)}
        </MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={() => more("clip")}>{t.chapters.some}</MenuItem>
      </Word>
    ),
    number: list && list.kind !== "search" && list.entries.length > 1 && (
      <Word label={t.number.label} text={choice.number ? t.number.on : t.number.off}>
        <MenuItem selected={choice.number} onSelect={() => change({ number: true })}>
          {t.number.onItem}
        </MenuItem>
        <MenuItem selected={!choice.number} onSelect={() => change({ number: false })}>
          {t.number.offItem}
        </MenuItem>
      </Word>
    ),
    folder: (
      <Word label={t.folder.label} text={list && choice.sort === "list" ? t.folder.ofList(folderName(choice.folder)) : folderName(choice.folder)}>
        {[...new Set([usual ?? choice.folder, choice.folder])].map((folder) => (
          <MenuItem key={folder} selected={choice.folder === folder && !(list && choice.sort === "list")} onSelect={() => change({ folder, ...(choice.sort === "list" ? { sort: "none" } : {}) })}>
            {folderName(folder)}
          </MenuItem>
        ))}
        {list && (
          <MenuItem selected={choice.sort === "list"} onSelect={() => change({ sort: "list" })}>
            {t.folder.ofListItem}
          </MenuItem>
        )}
        {core.local && (
          <>
            <MenuSeparator />
            <MenuItem
              onSelect={async () => {
                const folder = await core.pickFolder();
                if (folder) change({ folder });
              }}
            >
              {t.folder.choose}
            </MenuItem>
          </>
        )}
      </Word>
    ),
    follow: (list?.kind === "channel" || list?.kind === "list") && (
      <Word label={t.follow.label} text={draft.follow ? t.follow.on : t.follow.off}>
        <MenuItem selected={draft.follow} onSelect={() => setFollow(id, true)}>
          {t.follow.onItem}
        </MenuItem>
        <MenuItem selected={!draft.follow} onSelect={() => setFollow(id, false)}>
          {t.follow.offItem}
        </MenuItem>
      </Word>
    ),
  });

  return <Words words={words} />;
}

const MARK = /^[,.]/;

/** The comma or the full stop after a word. */
const After = createContext<string | undefined>(undefined);

/** A sentence with words that you can click. */
export function Words({ words, className }: { words: React.ReactNode[]; className?: string }) {
  return (
    // This is a <div> because a menu can't go inside a <p>.
    <div className={className ?? "text-[0.9375rem] leading-7 text-pretty"}>
      {words.map((word, i) => {
        const next = words[i + 1];
        // The word before a text already includes the text's first comma or full stop.
        if (typeof word === "string") return <Fragment key={i}>{i && typeof words[i - 1] !== "string" ? word.replace(MARK, "") : word}</Fragment>;
        return (
          <After key={i} value={typeof next === "string" ? next.match(MARK)?.[0] : undefined}>
            {word}
          </After>
        );
      })}
    </div>
  );
}

export function Word({ label, text, children }: { label: string; text: string; children: React.ReactNode }) {
  const mark = useContext(After);
  return (
    <Menu
      label={label}
      trigger={
        // The comma goes inside the button. When a button takes two lines, a comma outside it is far from the last letter.
        <button type="button" className="word">
          <span>{text}</span>
          {mark && <i aria-hidden>{mark}</i>}
        </button>
      }
    >
      {children}
    </Menu>
  );
}

function Which({ draft: { id, marks, reversed }, list, onChooseVideos }: { draft: Draft; list: List; onChooseVideos: () => void }) {
  const all = list.entries.length;
  const on = marks.filter((mark) => mark.on).length;
  const had = list.entries.some((entry) => entry.had);
  const free = (at: number) => !list.entries[at].closed;
  return (
    <Word label={t.which.label} text={on === all ? t.which.all(all) : on ? t.which.some(on, all) : t.which.none}>
      <MenuItem selected={on === all} onSelect={() => markAll(id, free)}>
        {t.which.allItem}
      </MenuItem>
      {had && <MenuItem onSelect={() => markAll(id, (at) => free(at) && !list.entries[at].had)}>{t.which.newItem}</MenuItem>}
      {all > 10 && <MenuItem onSelect={() => markAll(id, (at) => free(at) && at < 10)}>{t.which.firstItem(10)}</MenuItem>}
      <MenuItem selected={on === 0} onSelect={() => markAll(id, () => false)}>
        {t.which.noneItem}
      </MenuItem>
      <MenuItem onSelect={onChooseVideos}>{t.which.chooseItem}</MenuItem>
      {list.kind !== "search" && (
        <>
          <MenuSeparator />
          <MenuItem checked={reversed} onSelect={() => reverse(id, !reversed)}>
            {t.which.reversed}
          </MenuItem>
        </>
      )}
    </Word>
  );
}

const usualExtras: Extra[] = ["description", "cover"];

/** "Only extras" needs at least one extra, so it adds the usual ones. They're removed if you go back to the video. */
function taking(take: Choice["take"], { take: now, extras }: Choice): Partial<Choice> {
  if (take === "extras") return extras.length ? { take } : { take, extras: usualExtras };
  return now === "extras" && String(extras) === String(usualExtras) ? { take, extras: [] } : { take };
}

function takeText({ take, clips }: Choice): string {
  if (take === "extras") return t.take.extras;
  const one = clips.length === 1 ? ([clock(clips[0].from, true), clock(clips[0].to, true)] as const) : null;
  if (take === "sound") return one ? t.take.soundClip(...one) : t.take.sound;
  if (one) return t.take.clip(...one);
  if (clips.length) return t.take.clips(clips.length);
  return take === "both" ? t.take.both : t.take.video;
}

function soundText({ languages }: Choice): string {
  if (!languages.length) return t.sound.original;
  return languages.length === 1 ? t.sound.one(languageName(languages[0])) : t.sound.many(languages.length);
}

function subtitlesText({ subtitles }: Choice): string {
  if (!subtitles?.languages.length) return t.subtitles.none;
  return subtitles.languages.length === 1 ? t.subtitles.one(languageName(subtitles.languages[0])) : t.subtitles.many(subtitles.languages.length);
}

/** The best quality and the two usual ones below it. The rest are in the options. */
function shortList(qualities: Quality[]): Quality[] {
  const [best, ...rest] = qualities;
  const usual = rest.filter(({ height }) => [1080, 720, 480].includes(height));
  return [best, ...(usual.length ? usual : rest)].slice(0, 3);
}
