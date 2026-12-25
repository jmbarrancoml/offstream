import { test as base, expect, type Page } from "@playwright/test";
import { spawn, type ChildProcess } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { Settings } from "@/core/types";

// The real page over the real core, as a phone sees them. Only yt-dlp and ffmpeg are fake: no test goes to the network.

const root = resolve(import.meta.dirname, "..");
const program = join(root, "src-tauri/target/debug/offstream-cli");
const pages = join(root, "dist");
const fake = join(root, "src-tauri/core/tests/fake-ytdlp.sh");

const freePort = () =>
  new Promise<number>((done) => {
    const door = createServer().listen(0, "127.0.0.1", () => {
      const { port } = door.address() as AddressInfo;
      door.close(() => done(port));
    });
  });

/** A server with its own folders. You can close it and open it again. */
export class Server {
  readonly room = mkdtempSync(join(tmpdir(), "ytdlp-real-"));
  readonly videos = join(this.room, "videos");
  key = "";
  private child?: ChildProcess;
  private constructor(readonly port: number) {}

  static async open(change: Partial<Settings> = {}) {
    for (const [what, how] of [[program, "cargo build -p ytdlp-core"], [join(pages, "index.html"), "pnpm build"]]) if (!existsSync(what)) throw new Error(`${what} is missing: run “${how}” first, or “pnpm check”, which does it`);
    const server = new Server(await freePort());
    server.seed({ browser: "none", ownYtdlp: fake, ownFfmpeg: fake, ...change });
    try {
      await server.start();
    } catch (error) {
      await server.close();
      throw error;
    }
    return server;
  }

  /** Leaves the settings where the server looks for them, so it never brings the real yt-dlp. */
  private seed(settings: Partial<Settings>) {
    const folder = join(this.room, "data/users/me");
    mkdirSync(folder, { recursive: true });
    const db = new DatabaseSync(join(folder, "app.db"));
    db.exec("CREATE TABLE notes (name TEXT PRIMARY KEY, body TEXT NOT NULL)");
    db.prepare("INSERT INTO notes VALUES ('settings', ?)").run(JSON.stringify(settings));
    db.close();
  }

  async start() {
    const env = { ...process.env, OFFSTREAM_REHEARSAL: join(this.room, "rehearsal") };
    const child = spawn(program, ["serve", "--port", `${this.port}`, "--pages", pages, "--to", this.videos, "--data", join(this.room, "data")], { env });
    this.child = child;
    let said = "";
    child.stderr.on("data", (text) => (said += text));
    child.stdout.on("data", (text) => (said += text));
    await expect
      .poll(async () => (child.exitCode === null ? fetch(this.address).then((answer) => `${answer.status}`, () => "nobody answers") : `it closed: ${said}`), { message: "the server opens", timeout: 15_000 })
      .toBe("200");
    this.key = said.match(/me: \S+#key=(\S+)/)![1];
  }

  async stop() {
    const child = this.child;
    if (!child || child.exitCode !== null) return;
    const closed = new Promise((done) => child.once("exit", done));
    child.kill("SIGTERM");
    await closed;
  }

  async close() {
    await this.stop();
    rmSync(this.room, { recursive: true, force: true });
  }

  get address() {
    return `http://127.0.0.1:${this.port}/`;
  }
  /** The address with its key, as the app gives it to you. */
  get invitation() {
    return `${this.address}#key=${this.key}`;
  }
  /** What the person finds in the folder of videos. */
  files() {
    return existsSync(this.videos) ? (readdirSync(this.videos, { recursive: true }) as string[]).sort() : [];
  }
  /** What the app wanted to do with the computer. */
  trashed() {
    const trash = join(this.room, "rehearsal/trash");
    return existsSync(trash) ? readdirSync(trash).sort() : [];
  }
  log() {
    return readFileSync(join(this.room, "data/users/me/log.txt"), "utf8");
  }

  /** Asks the core without the page. */
  async ask<T>(name: string, args: object = {}): Promise<T> {
    const answer = await fetch(`${this.address}api/${name}`, { method: "POST", headers: { Authorization: `Bearer ${this.key}` }, body: JSON.stringify(args) });
    const value = await answer.json();
    if (!answer.ok) throw new Error(`${name}: ${JSON.stringify(value)}`);
    return value as T;
  }
}

/** A test with a server that nobody else uses. A page error or a failed request makes it fail. */
export const test = base.extend<{ server: Server; entered: Page }>({
  server: async ({}, use) => {
    const server = await Server.open();
    await use(server);
    await server.close();
  },
  entered: async ({ page, server }, use) => {
    const wrong: string[] = [];
    page.on("pageerror", (error) => wrong.push(error.message));
    page.on("response", (answer) => answer.status() >= 500 && wrong.push(`${answer.status()} ${answer.url()}`));
    await page.goto(server.invitation);
    await page.locator("nav").waitFor();
    await use(page);
    expect(wrong).toEqual([]);
  },
});

export { expect };
