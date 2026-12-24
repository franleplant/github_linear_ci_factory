// What a screen reader says, and the keys that someone who uses one presses. Started by scripts/reader.sh.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { expect, say } from "../film";

const log = process.env.HEARD ?? "";

/** Everything Orca said so far. */
const spoken = (): string[] => [...readFileSync(log, "utf8").matchAll(/SPEECH OUTPUT: '([\s\S]*?)'\{'established'/g)].map((m) => (m[1] ?? "").trim());

export class Reader {
  private said = spoken().length;
  constructor(private readonly page: Page) {}

  /** What it said since the last key, once it has nothing more to say. */
  async heard(quiet = 400): Promise<string> {
    let all = spoken();
    for (let still = 0; still < quiet; ) {
      await this.page.waitForTimeout(100);
      const now = spoken();
      still = now.length === all.length ? still + 100 : 0;
      all = now;
    }
    return all.slice(this.said).join(", ");
  }

  /** Goes from the address, where a new window has its focus, into the page. */
  async start(): Promise<void> {
    const { width, height } = this.page.viewportSize() ?? { width: 1280, height: 800 };
    await this.page.mouse.click(width / 2, height - 5);
    await this.heard(1500);
  }

  /** Looks for a link from the top of the page, opens it, and gives back what is said there. */
  async follow(link: RegExp): Promise<string> {
    await this.press("ctrl+Home");
    // What a part of the page is called is said before what is in it.
    await this.until("k", new RegExp(link.source.replace(/^\^/, "(^|, )")));
    return await this.press("Return");
  }

  /** Presses keys as a person does, so that they pass the screen reader first. */
  async press(...keys: string[]): Promise<string> {
    let all = "";
    for (const key of keys) {
      this.said = spoken().length;
      execFileSync("xdotool", ["key", "--clearmodifiers", key]);
      // Without the name of the key itself, which it says too.
      all = (await this.heard()).replace(/^(left (control|shift)|return|tab|down|[a-z])(, |$)/, "");
      await say(this.page, `${key}: “${all}”`);
    }
    return all;
  }

  async type(text: string): Promise<void> {
    execFileSync("xdotool", ["type", "--delay", "40", text]);
    await this.heard();
  }

  /** Presses a key again and again until it says something, as someone looks for a thing by ear. */
  async until(key: string, says: RegExp, most = 40): Promise<string> {
    const all: string[] = [];
    for (let i = 0; i < most; i++) {
      const now = await this.press(key);
      if (says.test(now)) return now;
      all.push(now);
    }
    expect(all, `${key} ${most} times never said ${says}`).toEqual([]);
    return "";
  }
}
