<img src="src/icon.svg" width="96" alt="" />

# Offstream

A Mac app that downloads videos with [yt-dlp](https://github.com/yt-dlp/yt-dlp). Paste a link and it tells you in one
sentence what it will save. Click the underlined words to change them.

![A video ready to download, and the queue below it](tests/pictures/downloads-light.png)

| ![The clip options, with a start and an end](tests/pictures/clip-light.png) | ![A list of 16 videos with 14 selected](tests/pictures/list-light.png) |
|---|---|
| Cut a clip before you download it | Choose which videos of a list to save |
| ![The library, with five files](tests/pictures/library-light.png) | ![Three channels, each with its rules](tests/pictures/following-light.png) |
| Search what you've downloaded | Follow a channel and choose what it downloads |
| ![The audio options, with languages, formats and tags](tests/pictures/sound-light.png) | ![The quality menu in dark mode](tests/pictures/quality-dark.png) |
| Save the audio, with its title, artist and album | Dark mode |

## Install it

[Download Offstream](https://github.com/jmbarrancoml/offstream/releases/latest/download/Offstream.dmg), open the file
and drag the app to Applications. It needs macOS 12 or later, on Apple silicon or Intel. It's tested on macOS 26 with
Apple silicon. The Intel version has run through Rosetta, but not on an Intel Mac.

> [!IMPORTANT]
> **macOS blocks Offstream the first time you open it**, because Apple hasn't verified it yet. That needs a paid
> developer account, which is still pending. Until then, you have to allow it yourself:
>
> 1. Open Offstream and close the warning.
> 2. In System Settings, go to Privacy & Security, scroll down and click **Open Anyway**. The button stays there for
>    about an hour.
> 3. Enter your password. After that, it opens like any other app.

The first time, the app downloads yt-dlp, Deno and ffmpeg, and checks each one against its published checksum. If you
have Deno or ffmpeg from Homebrew, it uses yours. To save the photos on a page, install
[gallery-dl](https://github.com/mikf/gallery-dl) with Homebrew, pipx or uv.

The app looks for a new yt-dlp once a day. It doesn't update itself yet, but new versions will be in
[Releases](https://github.com/jmbarrancoml/offstream/releases).

## Is it safe?

Yes. All the code is here, and you can read it or build the app yourself with the commands below.

There's no account to create, and it has no ads or tracking. It connects to the sites you download from, to GitHub for
yt-dlp and Deno, and to [ffmpeg.martin-riedl.de](https://ffmpeg.martin-riedl.de) for ffmpeg. It also uses MusicBrainz
when you look up a song, SponsorBlock when you mark or cut sponsors, and the notification service you set up, if any.

## Build it

```bash
pnpm install
pnpm dev             # the interface in a browser, with sample downloads
pnpm tauri dev       # the real app
pnpm tauri build     # the app for your Mac
pnpm run installer   # the file in Releases, for Apple silicon and Intel
```

For the installer, Rust also needs the target of the other kind of Mac. On Apple silicon, add it with
`rustup target add x86_64-apple-darwin`. On Intel, the target is `aarch64-apple-darwin`. Windows, Linux and Docker
aren't tested yet.

## From the browser

The extension is for Chrome, Edge, Brave and Firefox. To install it in Chrome, open `chrome://extensions`, turn on
"Developer mode" and load the `extension` folder with "Load unpacked". Its button sends the page you're on. To send
a link, right-click it.

If you'd rather not install it, save this as a bookmark and click it on a video's page:

```
javascript:location.href='offstream://add?url='+encodeURIComponent(location.href)
```

## From a phone or another program

In Settings › Phone and browser, turn on "Let my phone and my browser send links". The address it gives you includes a
key, and anyone who has it can see your downloads, add more and delete them. Use it on a network you trust, because the
connection isn't encrypted.

<img src="tests/pictures/downloads-phone.png" width="280" alt="The same video and queue on a phone" />

With the key you can also send a link from another program:

```bash
curl http://127.0.0.1:8765/add -H "Authorization: Bearer YOUR_KEY" -d '{"url":"https://example.com/video"}'
```

To send links from the Share menu of an iPhone, make a shortcut that receives URLs and add the action "Get Contents of
URL". Give it the address of your Mac with `/add` at the end, the POST method, the same `Authorization` header and a
JSON body with the link in `url`.

## From the terminal

```bash
cd src-tauri && cargo run -p ytdlp-core --bin offstream-cli -- help
```

`get` downloads a link and waits until it finishes. `add` sends it to the app, which must be open. `serve` runs the
page for phones without the app.

## On a server

```bash
docker build -t offstream .
docker run -d --name offstream -p 8765:8765 -v offstream-data:/data -v ~/Downloads/server:/downloads offstream
docker logs offstream                      # shows the address and its key
docker exec offstream offstream-cli user ana --data /data
docker restart offstream                   # gives ana access, with a separate queue and folder
```

The address in the logs has the container's IP. Replace it with your server's.

## Where things are

| Folder | What it has |
|---|---|
| `src-tauri/core` | Links, choices, the queue, the library, the engine and the page for phones, without a window |
| `src-tauri/src` | The window, its menus and the commands that the interface calls |
| `src` | The interface: `sentence`, `details` and `screens` |
| `extension` | The browser extension |
| `dev` | The sample downloads that `pnpm dev` and the interface tests use |
| `tests` | The interface tests and the pictures they compare |
| `coverage` | The 2,894 requests from users of 13 similar apps, each with the feature that answers it |

The logo is `src/icon.svg`. `pnpm tauri icon src/icon.svg` makes the app's icons from it.

## Tests

```bash
pnpm check          # before each commit, without the network
pnpm check --quick  # leaves out the browsers and the window
pnpm check --all    # also makes real videos with yt-dlp and ffmpeg, and downloads 250 MB
```

`pnpm install` sets up the git hook that runs `pnpm check`. If a step fails, you see its output and the command to
repeat it. The interface tests run in the Chrome you already have and in WebKit, which you install once with
`pnpm exec playwright install webkit`.

| Step | What it checks |
|---|---|
| `types`, `warnings` | TypeScript's types and clippy's warnings |
| `units` | Sizes, dates and texts, and that the interface and the core agree on every type and call |
| `features` | Each feature has a test |
| `core` | The queue, the library, the channels and the page for phones, with a fake yt-dlp |
| `browsers` | Each control does what it says, in Chrome and WebKit, and the page for phones works with the Rust core |
| `window` | The app itself, with its window hidden |
| `videos` | The files that yt-dlp and ffmpeg make: length, codecs, tags and subtitles |
| `network` | The download of yt-dlp, Deno and ffmpeg, and a YouTube film saved in five ways |

`browsers` also compares each screen with its picture in `tests/pictures`. If you changed the look on purpose, run
`pnpm pictures` and look at the new ones before you commit them.

## License

MIT. The font is Geist, under the [SIL Open Font License](src/fonts/LICENSE). The sample videos are Big Buck Bunny and
Sintel, by the [Blender Foundation](https://studio.blender.org/films/), under CC BY 3.0.
