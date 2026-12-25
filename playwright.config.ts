import { defineConfig } from "@playwright/test";

const pretend = ["actions.spec.ts", "choices.spec.ts", "controls.spec.ts", "screens.spec.ts", "settings.spec.ts", "surprises.spec.ts"];
const port = 1422;
const address = `http://localhost:${port}`;

export default defineConfig({
  testDir: "tests",
  testMatch: "*.spec.ts",
  fullyParallel: true,
  timeout: 30_000,
  // No tolerance, because the app's greys are close to each other and a comma out of place is only a few pixels.
  expect: { toHaveScreenshot: { threshold: 0, maxDiffPixels: 0 } },
  snapshotPathTemplate: "{testDir}/pictures/{arg}{ext}",
  use: { baseURL: address, locale: "en-US", viewport: { width: 1180, height: 800 } },
  projects: [
    { name: "chrome", testMatch: pretend, use: { channel: "chrome" } },
    // The window of the app on a Mac is WebKit, like Safari.
    { name: "webkit", testMatch: pretend, use: { browserName: "webkit" } },
    { name: "real", testMatch: "real.spec.ts", use: { browserName: "webkit" } },
  ],
  webServer: {
    // A build of the page with the fake core. The `pnpm dev` server compiles on each request and crashes with this many tests.
    command: `pnpm exec vite build --mode development --outDir build/pretend --logLevel warn && pnpm exec vite preview --outDir build/pretend --port ${port} --strictPort`,
    env: { NODE_ENV: "development" },
    url: address,
  },
});
