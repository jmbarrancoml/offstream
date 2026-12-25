<img src="src/icon.svg" width="96" alt="" />

# Offstream

A Mac app for [yt-dlp](https://github.com/yt-dlp/yt-dlp). Paste a link and the app tells you in one sentence what
it will save. Press the underlined words to change them.

![A video ready to download, and the queue below it](tests/pictures/downloads-light.png)

The first time you open it, the app downloads yt-dlp, Deno and ffmpeg, and checks each one against its published
checksum. If you have Deno or ffmpeg from Homebrew, it uses yours. It checks for a new yt-dlp once a day. To save
the photos on a page, install [gallery-dl](https://github.com/mikf/gallery-dl) with Homebrew, pipx or uv.

There is no installer yet. You build it with the commands below. It's tested on a Mac, but not yet on Windows, Linux
or Docker.

## Run it

```bash
pnpm install
pnpm dev          # the interface in a browser, with sample downloads
pnpm tauri dev    # the real app
pnpm tauri build --bundles app
```

## From the browser

The extension is for Chrome, Edge, Brave and Firefox. To install it in Chrome, open `chrome://extensions`, turn on
"Developer mode" and load the `extension` folder with "Load unpacked". Its button sends the page you're on. To send
a link, right-click it.

If you'd rather not install it, save this as a bookmark and click it on a video's page:

```
javascript:location.href='offstream://add?url='+encodeURIComponent(location.href)
```

## From a phone or another program

Turn on "Phone and browser" in Settings. The address it gives you includes a key, and anyone who has it can see your
downloads, add more and delete them. Use it on a network you trust, because the connection isn't encrypted.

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

The logo is `src/icon.svg`. `pnpm tauri icon src/icon.svg` makes the icons of the app from it.

## Tests

```bash
pnpm check          # before each commit, without the network
pnpm check --quick  # leaves out the browsers and the window
pnpm check --all    # also makes real videos with yt-dlp and ffmpeg, and downloads 250 MB
```

`pnpm install` sets up the git hook that runs `pnpm check`. If a step fails, you see its output and the command to
repeat it. The first time, install the test browser with `pnpm exec playwright install webkit`. The others run in
the Chrome you already have.

| Step | What it checks |
|---|---|
| `types`, `warnings` | TypeScript, and clippy without a single warning |
| `units` | Sizes, dates and texts, and that the interface and the core agree on every type and call |
| `features` | Each feature has a test |
| `core` | The queue, the library, the channels and the page for phones, with a fake yt-dlp |
| `browsers` | Each control asks for what it says, in Chrome and WebKit, and the page for phones works over the real core |
| `window` | The app itself, with its window hidden |
| `videos` | The files that yt-dlp and ffmpeg make: length, codecs, tags and subtitles |
| `network` | The download of yt-dlp, Deno and ffmpeg, and a YouTube film saved in five ways |

`browsers` also compares each screen with its picture in `tests/pictures`. If you changed the look on purpose, run
`pnpm pictures` and look at the new ones before you commit them.

## License

MIT. The font is Geist, under the [SIL Open Font License](src/fonts/LICENSE). The sample videos are Big Buck Bunny and
Sintel, by the [Blender Foundation](https://studio.blender.org/films/), under CC BY 3.0.
