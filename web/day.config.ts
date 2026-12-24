import { defineConfig } from "@playwright/test";
export default defineConfig({ testDir: "e2e", outputDir: "/tmp/w/dayout", workers: 1, timeout: 600_000, projects: [{ name: "scripts", testMatch: "day.ts" }],
  use: { channel: "chromium", baseURL: process.env.E2E_URL, video: "off", actionTimeout: 15_000 } });
