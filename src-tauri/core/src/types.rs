//! The types that the core and the window share. Keep them the same as the ones in `src/core/types.ts`.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
    H264,
    H265,
    Av1,
    Vp9,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundCodec {
    Aac,
    Opus,
    Mp3,
    Ac3,
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Picture {
    pub format: String,
    /// 1080 for "1080p", also when the video is wider or taller than usual. 0 when the site doesn't say.
    pub height: u32,
    pub fps: f64,
    pub codec: VideoCodec,
    pub hdr: bool,
    pub ext: String,
    pub bytes: Option<u64>,
    pub has_sound: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Sound {
    pub format: String,
    pub language: Option<String>,
    pub original: bool,
    pub codec: SoundCodec,
    pub kbps: Option<f64>,
    pub channels: Option<u32>,
    pub ext: String,
    pub bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Subtitle {
    pub language: String,
    pub name: String,
    pub automatic: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub title: String,
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strip {
    pub width: f64,
    pub height: f64,
    pub columns: u32,
    pub rows: u32,
    /// Seconds from one frame to the next.
    pub every: f64,
    pub sheets: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Live {
    No,
    Now,
    Upcoming,
}

/// If it has no pictures or sounds, the app hasn't read the video yet. The videos of a list start like this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Probe {
    pub url: String,
    /// Its place in the page, from 1, when a page has several videos and they have no address of their own.
    #[serde(default)]
    pub item: Option<u32>,
    pub id: String,
    pub site: String,
    pub title: String,
    pub author: Option<String>,
    /// The address of the channel.
    #[serde(default)]
    pub home: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    /// YYYY-MM-DD
    pub published: Option<String>,
    pub live: Live,
    pub pictures: Vec<Picture>,
    pub sounds: Vec<Sound>,
    pub subtitles: Vec<Subtitle>,
    pub chapters: Vec<Chapter>,
    pub strip: Option<Strip>,
    /// How many photos the page has, when it has those and no video.
    #[serde(default)]
    pub photos: Option<u32>,
    /// The page where the app found this video. Many sites only give the video if you come from that page.
    #[serde(default)]
    pub from: Option<String>,
}

impl Probe {
    /// A video that the app hasn't read yet, with the details from a list or a search.
    pub fn light(url: &str, title: &str) -> Self {
        Self {
            url: url.into(),
            item: None,
            id: String::new(),
            site: crate::links::address(url).split('/').next().unwrap_or_default().into(),
            title: title.into(),
            author: None,
            home: None,
            duration: None,
            thumbnail: None,
            published: None,
            live: Live::No,
            pictures: vec![],
            sounds: vec![],
            subtitles: vec![],
            chapters: vec![],
            strip: None,
            photos: None,
            from: None,
        }
    }

    pub fn is_light(&self) -> bool {
        self.pictures.is_empty() && self.sounds.is_empty() && self.photos.is_none()
    }

    pub fn key(&self) -> String {
        crate::links::key(&self.url, &self.id, self.item)
    }
}

impl Entry {
    pub fn of(probe: &Probe) -> Self {
        Self {
            url: probe.url.clone(),
            item: probe.item,
            id: probe.id.clone(),
            title: probe.title.clone(),
            author: probe.author.clone(),
            duration: probe.duration,
            thumbnail: probe.thumbnail.clone(),
            published: probe.published.clone(),
            kind: EntryKind::Video,
            closed: false,
            had: false,
        }
    }

    pub fn key(&self) -> String {
        crate::links::key(&self.url, &self.id, self.item)
    }

    pub fn probe(&self, site: &str) -> Probe {
        Probe {
            item: self.item,
            id: self.id.clone(),
            site: site.into(),
            author: self.author.clone(),
            duration: self.duration,
            thumbnail: self.thumbnail.clone(),
            published: self.published.clone(),
            ..Probe::light(&self.url, &self.title)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Video,
    Short,
    Live,
}

/// One video of a list, with the few details that the list gives.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub url: String,
    pub item: Option<u32>,
    pub id: String,
    pub title: String,
    pub author: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    /// YYYY-MM-DD
    pub published: Option<String>,
    pub kind: EntryKind,
    /// Only for members, private or deleted.
    pub closed: bool,
    /// You have downloaded it before.
    #[serde(default)]
    pub had: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListKind {
    /// A channel or a user, which can publish new videos.
    Channel,
    List,
    Search,
    /// A page with several videos that isn't a list.
    Page,
    /// Links that you pasted together.
    Links,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub kind: ListKind,
    pub url: String,
    pub title: String,
    pub entries: Vec<Entry>,
    /// The list is longer than what the app has read.
    pub more: bool,
}

/// The place of a download in the list it came from.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InList {
    pub title: String,
    pub place: u32,
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Take {
    Video,
    Sound,
    Both,
    /// Only the extras, like the description, the comments or the cover.
    Extras,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Prefer {
    Compatible,
    Quality,
    Small,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Auto,
    Mp4,
    Mkv,
    Webm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SoundFormat {
    Original,
    Mp3,
    M4a,
    Opus,
    Flac,
    Wav,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Inside,
    Beside,
    /// Drawn on the picture, so every player shows them.
    Burned,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SubtitleChoice {
    pub languages: Vec<String>,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    None,
    Author,
    Site,
    Kind,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileDate {
    Downloaded,
    Published,
}

/// The file's tags. The ones you leave empty keep the site's values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub genre: String,
}

/// Where the video goes afterwards, which decides how to convert it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    #[default]
    None,
    /// H.264 and AAC in an MP4.
    Anywhere,
    /// ProRes, for Premiere, Final Cut and Resolve.
    Editing,
    /// Small enough for WhatsApp and other chats.
    Chat,
    Gif,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    #[default]
    Original,
    Square,
    Vertical,
}

/// What can come with a video, each one in its own file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Extra {
    Description,
    Comments,
    Chat,
    Cover,
    Info,
    /// The subtitles as plain text.
    Transcript,
    /// The subtitles as the lyrics of a song.
    Lyrics,
    /// What Plex, Jellyfin and Kodi read.
    Nfo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum After {
    #[default]
    Nothing,
    Open,
    Reveal,
}

fn normal_speed() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub take: Take,
    pub height: Option<u32>,
    pub prefer: Prefer,
    pub format: Option<String>,
    pub container: Container,
    pub sound_format: SoundFormat,
    pub languages: Vec<String>,
    pub subtitles: Option<SubtitleChoice>,
    pub clips: Vec<Clip>,
    pub exact: bool,
    pub folder: String,
    pub sort: Sort,
    pub name: Option<String>,
    pub date: FileDate,

    /// The template for the name, like "{author} - {title}". If you write a name, the app uses yours.
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub no_emoji: bool,
    /// Puts the place in the list before the name.
    #[serde(default)]
    pub number: bool,
    #[serde(default)]
    pub tags: Tags,
    #[serde(default)]
    pub square_cover: bool,
    /// One file for each chapter.
    #[serde(default)]
    pub split: bool,
    /// All the clips in one file.
    #[serde(default)]
    pub join: bool,
    /// Kinds of SponsorBlock to turn into chapters, and kinds to cut out.
    #[serde(default)]
    pub mark: Vec<String>,
    #[serde(default)]
    pub cut: Vec<String>,
    #[serde(default)]
    pub target: Target,
    #[serde(default)]
    pub shape: Shape,
    /// The same volume for every file.
    #[serde(default)]
    pub even: bool,
    #[serde(default)]
    pub no_silence: bool,
    #[serde(default = "normal_speed")]
    pub tempo: f64,
    #[serde(default)]
    pub extras: Vec<Extra>,
    /// A live video from its start instead of from now.
    #[serde(default)]
    pub from_start: bool,
    /// Keeps the download out of the library and the log. The queue forgets it when the app closes.
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub after: After,
    /// A program to run with the path of the file.
    #[serde(default)]
    pub script: Option<String>,
    #[serde(default)]
    pub watched: bool,
    /// Your own options for yt-dlp.
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub recipe: Option<String>,
}

/// A choice saved with a name. It only has the fields that differ from the default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub choice: serde_json::Map<String, serde_json::Value>,
    /// The sites or channels where the app uses it without asking, like "youtube.com" or "youtube.com/@Blender".
    #[serde(default)]
    pub sites: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quality {
    pub height: u32,
    pub fps: f64,
    pub hdr: bool,
    pub bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// The extension of the final file, after any conversion.
    pub out: String,
    pub bytes: Option<u64>,
    pub picture: Option<Picture>,
    pub sounds: Vec<Sound>,
    pub ext: String,
    pub qualities: Vec<Quality>,
    /// The file types that can hold this picture and this sound.
    pub containers: Vec<Container>,
    pub command: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ready {
    pub probe: Probe,
    pub choice: Choice,
    pub plan: Plan,
    /// The videos, when the link is a list. The probe is then the one of the list itself.
    pub list: Option<List>,
    /// The file, when you already have this video.
    pub had: Option<String>,
    /// The list that this video belongs to, when the link says it.
    pub whole: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TroubleKind {
    Login,
    Bot,
    Private,
    Members,
    Age,
    Region,
    Gone,
    Protected,
    Upcoming,
    /// The video has a password of its own.
    Password,
    /// A page with photos, which gallery-dl downloads.
    Photos,
    SlowDown,
    Blocked,
    Space,
    Offline,
    Folder,
    Cookies,
    Unsupported,
    Format,
    Engine,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    pub kind: TroubleKind,
    pub detail: String,
}

impl Trouble {
    pub fn new(kind: TroubleKind, detail: impl ToString) -> Self {
        Self { kind, detail: detail.to_string() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Running,
    Paused,
    Failed,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Reading,
    Starting,
    Picture,
    Sound,
    Joining,
    Converting,
    Moving,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub probe: Probe,
    pub choice: Choice,
    pub state: State,
    pub step: Step,
    pub bytes: u64,
    pub total: Option<u64>,
    pub speed: Option<f64>,
    pub left: Option<f64>,
    pub trouble: Option<Trouble>,
    /// Seconds since 1970.
    pub retry_at: Option<f64>,
    pub files: Vec<String>,
    /// How much of a conversion is done, from 0 to 1.
    #[serde(default)]
    pub part: Option<f64>,
    #[serde(default)]
    pub list: Option<InList>,
    /// It waits until this moment, in seconds since 1970.
    #[serde(default)]
    pub start_at: Option<f64>,
    /// The followed channel or list that it comes from, if any.
    #[serde(default)]
    pub follow: Option<String>,
}

impl Job {
    pub fn new(probe: Probe, choice: Choice) -> Self {
        let total = crate::choice::plan(&probe, &choice).bytes;
        let id = uuid::Uuid::new_v4().to_string();
        Self { id, probe, choice, state: State::Waiting, step: Step::Starting, bytes: 0, total, speed: None, left: None, trouble: None, retry_at: None, files: vec![], part: None, list: None, start_at: None, follow: None }
    }
}

/// When to start a download, and the list or channel that it comes from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Origin {
    pub list: Option<InList>,
    pub start_at: Option<f64>,
    pub follow: Option<String>,
    /// Adds it to the queue without starting it.
    pub paused: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keep {
    /// The newest ones to keep.
    pub count: Option<u32>,
    pub days: Option<u32>,
}

/// Which videos of a channel to take.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rules {
    pub no_shorts: bool,
    pub no_lives: bool,
    pub no_members: bool,
    /// Words that the title must have (one of them), and words that it can't have. Separated by commas.
    pub with: String,
    pub without: String,
    /// YYYY-MM-DD
    pub from: Option<String>,
    /// Seconds.
    pub shortest: Option<f64>,
    pub longest: Option<f64>,
    pub per_day: Option<u32>,
}

impl Default for Rules {
    fn default() -> Self {
        Self { no_shorts: true, no_lives: false, no_members: true, with: String::new(), without: String::new(), from: None, shortest: None, longest: None, per_day: None }
    }
}

/// A channel or a list that you follow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Follow {
    pub id: String,
    pub kind: ListKind,
    pub url: String,
    pub title: String,
    pub thumbnail: Option<String>,
    pub choice: Choice,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub keep: Keep,
    #[serde(default)]
    pub paused: bool,
    /// Doesn't tell you when one of its downloads finishes.
    #[serde(default)]
    pub quiet: bool,
    /// The app has already noted the videos that were there when you started following.
    #[serde(default)]
    pub begun: bool,
    /// When the app last checked it, in seconds since 1970.
    #[serde(default)]
    pub checked: f64,
    /// How many videos it downloaded on the day in `counted`.
    #[serde(default)]
    pub today: u32,
    #[serde(default)]
    pub counted: String,
    #[serde(default)]
    pub trouble: Option<Trouble>,
}

impl Follow {
    pub fn new(kind: ListKind, url: &str, title: &str, choice: Choice) -> Self {
        let id = uuid::Uuid::new_v4().to_string();
        Self { id, kind, url: url.into(), title: title.into(), thumbnail: None, choice, rules: Rules::default(), keep: Keep::default(), paused: false, quiet: false, begun: false, checked: 0.0, today: 0, counted: String::new(), trouble: None }
    }
}

/// One of the videos that you chose in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    pub entry: Entry,
    pub place: u32,
    /// The options that you changed only for this video, like `{ "height": 720 }`.
    #[serde(default)]
    pub own: serde_json::Map<String, serde_json::Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Sound,
    /// Texts and pictures.
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub url: String,
    pub site: String,
    pub title: String,
    pub author: Option<String>,
    pub duration: Option<f64>,
    pub thumbnail: Option<String>,
    pub kind: Kind,
    pub quality: String,
    pub path: String,
    /// The main file and the ones that came with it, like subtitles.
    pub files: Vec<String>,
    pub bytes: u64,
    pub finished: u64,
    #[serde(default)]
    pub missing: bool,
    /// A key that two downloads of the same video share.
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub follow: Option<String>,
    #[serde(default)]
    pub published: Option<String>,
    /// The channel's cleanup doesn't delete it.
    #[serde(default)]
    pub protected: bool,
    /// The site doesn't have it any more.
    #[serde(default)]
    pub gone: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Browser {
    None,
    Safari,
    Chrome,
    Firefox,
    Brave,
    Edge,
}

impl Browser {
    /// The name yt-dlp uses.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::Safari => Some("safari"),
            Self::Chrome => Some("chrome"),
            Self::Firefox => Some("firefox"),
            Self::Brave => Some("brave"),
            Self::Edge => Some("edge"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Nightly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyUse {
    Always,
    /// Only after a site says that the video isn't available in your country.
    Blocked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ip {
    Any,
    V4,
    V6,
}

/// A user name for a site. Its password is in the Keychain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub site: String,
    pub user: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeKind {
    Telegram,
    Discord,
    Ntfy,
    Webhook,
}

/// A service that gets a message when a download finishes or fails.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub kind: NoticeKind,
    /// The address, or the token of a Telegram bot.
    pub to: String,
    /// The chat of Telegram.
    #[serde(default)]
    pub chat: String,
    /// One message for a whole list, instead of one for each video.
    #[serde(default)]
    pub grouped: bool,
}

/// The settings of the server for phones, the browser extension and other programs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remote {
    pub on: bool,
    /// Lets other devices on your network connect too.
    pub network: bool,
    pub port: u16,
    pub key: String,
}

impl Default for Remote {
    fn default() -> Self {
        Self { on: false, network: false, port: 8765, key: String::new() }
    }
}

/// A setting that wasn't saved gets its default value, so an update can add new ones.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub folder: String,
    pub height: Option<u32>,
    pub prefer: Prefer,
    pub sort: Sort,
    pub date: FileDate,
    pub parallel: usize,
    pub limit: Option<u64>,
    pub pause: u64,
    pub low_priority: bool,
    pub offer_clipboard: bool,
    pub notify: bool,
    pub browser: Browser,
    pub cookies_file: Option<String>,
    pub channel: Channel,
    pub own_ytdlp: Option<String>,
    pub own_ffmpeg: Option<String>,
    pub theme: String,
    pub text: String,
    pub compact: bool,

    pub recipes: Vec<Recipe>,
    /// Starts a link as soon as you paste it.
    pub quick: bool,
    pub template: Option<String>,
    pub no_emoji: bool,
    pub proxy: Option<String>,
    pub proxy_use: ProxyUse,
    /// The sites that go through the proxy. Empty means all.
    pub proxy_sites: Vec<String>,
    pub ip: Ip,
    pub netrc: bool,
    pub accounts: Vec<Account>,
    pub plugins: Option<String>,
    /// Hours of the day when it can download, like 1 and 7.
    pub hours: Option<(u8, u8)>,
    /// How often to check what you follow, in hours.
    pub follow_every: u32,
    pub notices: Vec<Notice>,
    /// The folder where the app saves a copy of the settings each time they change.
    pub backup: Option<String>,
    /// "system", "en" or "es".
    pub language: String,
    pub menu_bar: bool,
    pub dock: bool,
    /// Keeps the computer awake while it downloads.
    pub awake: bool,
    pub at_login: bool,
    pub remote: Remote,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folder: crate::files::home().join("Downloads").to_string_lossy().into(),
            height: None,
            prefer: Prefer::Compatible,
            sort: Sort::None,
            date: FileDate::Downloaded,
            parallel: 2,
            limit: None,
            pause: 0,
            low_priority: false,
            offer_clipboard: true,
            notify: true,
            browser: Browser::None,
            cookies_file: None,
            channel: Channel::Stable,
            own_ytdlp: None,
            own_ffmpeg: None,
            theme: "system".into(),
            text: "normal".into(),
            compact: false,
            recipes: vec![],
            quick: false,
            template: None,
            no_emoji: false,
            proxy: None,
            proxy_use: ProxyUse::Always,
            proxy_sites: vec![],
            ip: Ip::Any,
            netrc: false,
            accounts: vec![],
            plugins: None,
            hours: None,
            follow_every: 6,
            notices: vec![],
            backup: None,
            language: "system".into(),
            menu_bar: true,
            dock: true,
            awake: true,
            at_login: false,
            remote: Remote::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineState {
    Ready,
    Installing,
    Checking,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub state: EngineState,
    pub progress: Option<f64>,
    pub ytdlp: Option<String>,
    pub deno: Option<String>,
    pub ffmpeg: Option<String>,
    pub previous: Option<String>,
    /// The version of gallery-dl, if you have it.
    #[serde(default)]
    pub gallery: Option<String>,
    /// This ffmpeg can burn in subtitles.
    #[serde(default)]
    pub burns: bool,
    pub trouble: Option<Trouble>,
}
