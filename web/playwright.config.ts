import { defineConfig } from "@playwright/test";

// Started by scripts/e2e.sh, which gives each run its own Plumbline and its own database.
const filming = process.env.RECORD === "1";
export default defineConfig({
  testDir: "e2e",
  outputDir: "../evidence-out/web",
  workers: 1,
  timeout: filming ? 600_000 : 30_000,
  expect: { timeout: 5_000 },
  use: {
    // The browser people use, and not its smaller stand-in for scripts.
    channel: "chromium",
    baseURL: process.env.E2E_URL ?? "http://127.0.0.1:8080",
    viewport: { width: 1280, height: 800 },
    // Test runs keep one only to show a failure. Films come from scripts/record.sh.
    video: { mode: filming ? "on" : "retain-on-failure", size: { width: 1280, height: 800 } },
    permissions: ["clipboard-read", "clipboard-write"],
  },
});
