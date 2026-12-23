import { defineConfig, devices } from "@playwright/test";

// Started by scripts/e2e.sh, which gives each run its own Plumbline and its own database.
const filming = process.env.RECORD === "1";
// Two of the slowest. Projects are in an order in which both halves of e2e, see check.sh, take about as long.
const large = /WCAG|fits a phone/;
export default defineConfig({
  testDir: "e2e",
  outputDir: "../evidence-out/web",
  workers: 3,
  timeout: filming ? 600_000 : 30_000,
  expect: { timeout: 5_000 },
  // The check of every view comes last, when the others have left content in every area.
  projects: [
    { name: "scripts", testIgnore: ["every-view.spec.ts", "browsers.spec.ts"], workers: 1 },
    // The engines behind the main browsers (QUAL-7). Chrome and Edge share the one used above.
    { name: "Firefox", testMatch: "browsers.spec.ts", dependencies: ["scripts"], use: { browserName: "firefox", channel: "", permissions: [] } },
    { name: "every view", testMatch: "every-view.spec.ts", grepInvert: large, dependencies: ["scripts"] },
    { name: "every view, large", testMatch: "every-view.spec.ts", grep: large, dependencies: ["scripts"] },
    { name: "Safari", testMatch: "browsers.spec.ts", dependencies: ["scripts"], use: { browserName: "webkit", channel: "", permissions: [] } },
    { name: "iPhone", testMatch: "browsers.spec.ts", dependencies: ["scripts"], use: { ...devices["iPhone 15"], channel: "", permissions: [], video: "off" } },
  ],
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
