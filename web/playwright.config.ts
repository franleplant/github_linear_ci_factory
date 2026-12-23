import { defineConfig } from "@playwright/test";

// Started by scripts/e2e.sh, which gives each run its own Plumbline and its own database.
export default defineConfig({
  testDir: "e2e",
  outputDir: "../evidence-out/web",
  workers: 1,
  use: {
    // The browser people use, and not its smaller stand-in for scripts.
    channel: "chromium",
    baseURL: process.env.E2E_URL ?? "http://127.0.0.1:8080",
    viewport: { width: 1280, height: 800 },
    video: { mode: "on", size: { width: 1280, height: 800 } },
    permissions: ["clipboard-read", "clipboard-write"],
  },
});
