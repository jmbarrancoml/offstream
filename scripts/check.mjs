// Checks the whole app. It runs at the same time what doesn't wait for anything, and shows the output of what fails.
//
//   pnpm check          everything that works without the network
//   pnpm check --quick  what takes seconds: types, warnings and the tests that open no browser
//   pnpm check --all    also real videos through the real yt-dlp and ffmpeg, and downloads from the network

import { spawn } from "node:child_process";
import { join } from "node:path";
import { styleText } from "node:util";

const root = join(import.meta.dirname, "..");
const options = process.argv.slice(2);
const unknown = options.filter((option) => !["--quick", "--all"].includes(option));
if (unknown.length) {
  console.error(`Unknown option: ${unknown.join(" ")}. It takes --quick or --all.`);
  process.exit(2);
}
const [quick, all] = [options.includes("--quick"), options.includes("--all")];

const cargo = (rest) => `cargo ${rest}`;
const core = "src-tauri/core";

/**
 * What to run, in which folder, and what has to end well before. `when` leaves it out of the shorter checks.
 * The ones of cargo wait for each other by themselves, because they share a folder.
 */
const steps = {
  types: { run: "pnpm exec tsc --noEmit && pnpm exec tsc --noEmit -p tests" },
  units: { run: "pnpm exec vitest run" },
  features: { run: "python3 scripts/coverage.py" },
  warnings: { run: cargo("clippy --workspace --all-targets --features tauri/custom-protocol -- -D warnings"), in: "src-tauri" },
  core: { run: cargo("test --workspace"), in: "src-tauri" },
  page: { run: "pnpm exec vite build --logLevel warn", when: !quick },
  program: { run: cargo("build --bin offstream-cli"), in: core, when: !quick },
  browsers: { run: "pnpm exec playwright test", after: ["page", "program"], when: !quick },
  window: { run: cargo("test --test window --features tauri/custom-protocol"), in: "src-tauri", after: ["page"], when: !quick },
  videos: { run: cargo("test --test programs -- --ignored"), in: core, when: all },
  network: { run: cargo("test --test network -- --ignored --test-threads 1"), in: core, after: ["videos"], when: all },
};

const seconds = (since) => `${((performance.now() - since) / 1000).toFixed(0)} s`;
const start = performance.now();
const runs = {};

function run(name) {
  const { run: command, in: folder = ".", after = [] } = steps[name];
  runs[name] ??= Promise.all(after.map(run)).then((before) => {
    if (before.includes(false)) {
      console.log(`${styleText("yellow", "skipped")}  ${name}, because it needs ${after.join(" and ")}`);
      return false;
    }
    const since = performance.now();
    return new Promise((done) => {
      const child = spawn(command, { shell: true, cwd: join(root, folder), env: { ...process.env, FORCE_COLOR: "1", CARGO_TERM_COLOR: "always" } });
      let said = "";
      child.stdout.on("data", (text) => (said += text));
      child.stderr.on("data", (text) => (said += text));
      child.on("close", (code) => {
        console.log(`${code === 0 ? styleText("green", "ok     ") : styleText("red", "failed ")}  ${name.padEnd(9)} ${seconds(since)}`);
        if (code !== 0) console.log(`\n$ ${folder === "." ? "" : `cd ${folder} && `}${command}\n${said}`);
        done(code === 0);
      });
    });
  });
  return runs[name];
}

const wanted = Object.keys(steps).filter((name) => steps[name].when ?? true);
const failed = (await Promise.all(wanted.map(async (name) => ((await run(name)) ? null : name)))).filter(Boolean);
console.log(failed.length ? styleText("red", `\nFailed: ${failed.join(", ")}`) : `\nEverything works. It took ${seconds(start)}.`);
// `process.exit` would cut what is still on its way to a pipe, and with it the reason of the failure.
process.exitCode = failed.length ? 1 : 0;
