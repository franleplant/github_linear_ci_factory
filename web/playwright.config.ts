import { defineConfig, devices } from "@playwright/test";

// Started by scripts/e2e.sh, which gives each run its own Plumbline and its own database.
const filming = process.env.RECORD === "1";
const engine = process.env.ENGINE as "firefox" | "webkit" | undefined;
export default defineConfig({
  testDir: "e2e",
  outputDir: "../evidence-out/web",
  workers: 3,
  timeout: filming ? 600_000 : 30_000,
  expect: { timeout: 5_000 },
  // The journeys of PRODUCT.md use real containers, so they are a check of their own: scripts/check.sh journeys.
  // The check of every view comes last, when the others have left content in every area.
  projects: [
    // Whoever installs Plumbline: everything else needs their account and organization.
    { name: "setup", testMatch: "setup.spec.ts" },
    { name: "scripts", testIgnore: ["setup.spec.ts", "crawl.spec.ts", "every-view.spec.ts", "browsers.spec.ts", "journeys/**", "tour/**", "day/**", "reader/**"], workers: 1, dependencies: ["setup"] },
    ...(process.env.JOURNEYS === "1" ? [{ name: "journeys", testMatch: "journeys/**/*.spec.ts", workers: 1, timeout: 900_000, dependencies: ["setup"], use: { actionTimeout: 15_000 } }] : []),
    ...(process.env.TOUR ? [{ name: "tour", testMatch: "tour/**/*.spec.ts", workers: 1, timeout: 900_000, dependencies: ["setup"], use: { actionTimeout: 15_000 } }] : []),
    // The test day of QUAL-15, whose server has a clock of its own: scripts/day.sh.
    ...(process.env.DAY === "1" ? [{ name: "day", testMatch: "day/day.spec.ts", dependencies: ["setup"], use: { actionTimeout: 15_000 } }, { name: "monday", testMatch: "day/monday.spec.ts", timeout: 900_000, use: { actionTimeout: 15_000 } }] : []),
    // The product through a screen reader, in a window on a desktop of its own: scripts/reader.sh.
    ...(process.env.HEARD ? [{ name: "reader", testMatch: "reader/**/*.spec.ts", workers: 1, timeout: filming ? 900_000 : 240_000, dependencies: ["setup"], use: { launchOptions: { headless: false, args: ["--force-renderer-accessibility"] } } }] : []),
    // The scripts again in another engine: ENGINE=firefox or ENGINE=webkit, with --project engine. What needs a pretend passkey or the clipboard works in Chromium alone.
    ...(engine ? [{ name: "engine", testIgnore: ["setup.spec.ts", "crawl.spec.ts", "every-view.spec.ts", "browsers.spec.ts", "journeys/**", "tour/**", "day/**", "reader/**"], workers: 1, timeout: 60_000, dependencies: ["setup"], use: { browserName: engine, channel: "", permissions: [] } }] : []),
    { name: "crawl", testMatch: "crawl.spec.ts", dependencies: ["scripts"] },
    { name: "every view", testMatch: "every-view.spec.ts", dependencies: ["crawl"] },
    // The engines behind the main browsers (QUAL-7). Chrome and Edge share the one used above.
    // After hundreds of pages in one tab, Firefox now and then does work of its own for up to 7 seconds, once for more than 15, in which not
    // even a timer runs. It was seen before anything of ours was drawn, and never in 1,000 pages in each of the others.
    { name: "Firefox", testMatch: "browsers.spec.ts", dependencies: ["crawl"], expect: { timeout: 30_000 }, use: { browserName: "firefox", channel: "", permissions: [] } },
    { name: "Safari", testMatch: "browsers.spec.ts", dependencies: ["crawl"], use: { browserName: "webkit", channel: "", permissions: [] } },
    { name: "iPhone", testMatch: "browsers.spec.ts", dependencies: ["crawl"], use: { ...devices["iPhone 15"], channel: "", permissions: [], video: "off" } },
  ],
  use: {
    // The browser people use, and not its smaller stand-in for scripts.
    channel: "chromium",
    baseURL: process.env.E2E_URL ?? "http://127.0.0.1:8080",
    // The tour leaves room for its captions below the picture. In pixels it is 1.4 times this.
    viewport: process.env.TOUR ? { width: 1370, height: 700 } : { width: 1280, height: 800 },
    ...(process.env.TOUR ? { launchOptions: { args: ["--force-device-scale-factor=1.4"] } } : {}),
    // Test runs keep one only to show a failure. Films come from scripts/record.sh.
    video: { mode: process.env.TOUR ? "off" : filming ? "on" : "retain-on-failure", size: { width: 1280, height: 800 } },
    permissions: ["clipboard-read", "clipboard-write"],
  },
});
