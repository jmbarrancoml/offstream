import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  resolve: { alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) } },
  test: {
    include: ["tests/unit/*.test.ts"],
    // The words of the app ask the browser which language you speak.
    environment: "happy-dom",
    env: { TZ: "Europe/Madrid" },
  },
});
