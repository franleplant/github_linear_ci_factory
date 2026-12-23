import type { Page } from "@playwright/test";
import { expect, say, test } from "./film";
import { Agent, open, signIn } from "./product";

const says = (page: Page, text: string) => page.locator(".message", { hasText: text });

/** A second of film, made by the browser itself: a square that crosses the picture. */
async function clip(page: Page): Promise<Buffer> {
  const text = await page.evaluate(async () => {
    const canvas = Object.assign(document.createElement("canvas"), { width: 320, height: 180 });
    const ctx = canvas.getContext("2d") as CanvasRenderingContext2D;
    const tape = new MediaRecorder(canvas.captureStream(25), { mimeType: "video/webm" });
    const parts: Blob[] = [];
    tape.ondataavailable = (e) => parts.push(e.data);
    const done = new Promise((r) => {
      tape.onstop = r;
    });
    tape.start();
    for (let i = 0; i < 25; i++) {
      ctx.fillStyle = "#f4f4f2";
      ctx.fillRect(0, 0, 320, 180);
      ctx.fillStyle = "#1f6f5c";
      ctx.fillRect(i * 11, 65, 50, 50);
      await new Promise((r) => setTimeout(r, 40));
    }
    tape.stop();
    await done;
    const bytes = new Uint8Array(await new Blob(parts).arrayBuffer());
    return btoa(Array.from(bytes, (b) => String.fromCharCode(b)).join(""));
  });
  return Buffer.from(text, "base64");
}

test("a message holds pictures, videos, files and the organization's own emoji, and can wait", { tag: "@film" }, async ({ page, request, browser }) => {
  const sam = Agent.owner(request);
  const { id: channel } = await sam.use("chat_create_channel", { name: "new-look", purpose: "How the shop will look" });
  await signIn(page);

  await open(page, "chat/settings");
  await say(page, "A company has its own small pictures. Sam adds one, to use as an emoji.");
  const own = page.locator(".add-emoji");
  await own.getByLabel("Name").fill("launch-day");
  await own.getByLabel("Picture").setInputFiles({ name: "launch.png", mimeType: "image/png", buffer: await page.locator(".avatar").first().screenshot() });
  await own.getByRole("button", { name: "Add emoji" }).click();
  await expect(page.getByText(":launch-day:")).toBeVisible();

  await open(page, `chat/c/${channel}`);
  const box = page.getByRole("textbox", { name: "Write to new-look" });
  await expect(box).toBeEnabled();
  await say(page, "Pictures, videos and files go with the message, and are seen or played where it stands.");
  await page.locator('.composer input[type="file"]').setInputFiles([
    { name: "front.png", mimeType: "image/png", buffer: await page.screenshot() },
    { name: "opening.webm", mimeType: "video/webm", buffer: await clip(page) },
    { name: "prices.csv", mimeType: "text/csv", buffer: Buffer.from("size,price\nsmall,4\n") },
  ]);
  await box.fill("**Here it is** :launch-day:");
  // Enter alone would send it.
  for (const line of ["", "```ts", "const price = 4;", "```"]) {
    await page.keyboard.press("Shift+Enter");
    await page.keyboard.type(line);
  }
  await expect(page.locator(".chat-attached li[aria-busy=false]")).toHaveCount(3);
  await page.keyboard.press("Enter");
  const m = says(page, "Here it is");
  await expect(m.locator("strong", { hasText: "Here it is" })).toBeVisible();
  await expect(m.getByRole("img", { name: "front.png" })).toBeVisible();
  await expect(m.getByRole("link", { name: /prices\.csv/ })).toBeVisible();
  const video = m.locator("video");
  await video.scrollIntoViewIfNeeded();
  // It plays, so what arrived is the film and not only its name.
  await video.evaluate(async (v: HTMLVideoElement) => {
    v.muted = true;
    await v.play();
  });
  await expect.poll(() => video.evaluate((v: HTMLVideoElement) => v.currentTime)).toBeGreaterThan(0.3);
  // The code has its colors, and the emoji is the picture that was added.
  await expect.poll(() => m.locator("pre").evaluate((e) => new Set([...e.querySelectorAll("span")].map((s) => getComputedStyle(s).color)).size)).toBeGreaterThan(1);
  await expect.poll(() => m.locator('img[alt=":launch-day:"], img[title=":launch-day:"]').first().evaluate((i: HTMLImageElement) => i.naturalWidth)).toBeGreaterThan(0);

  await say(page, "Everything can be done from the keyboard. The right arrow goes to what can be done with a message.");
  await m.focus();
  await page.keyboard.press("ArrowRight");
  await expect(m.getByRole("button", { name: "React with 👍" })).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(m).toBeFocused();
  await page.keyboard.press("e");
  const edit = page.getByRole("textbox", { name: "Edit message" });
  await edit.fill("**Here it is, once more** :launch-day:");
  await edit.press("Enter");
  await expect(says(page, "Here it is, once more")).toContainText("edited");
  await say(page, "A message that was changed says so.");

  await say(page, "What Sam has not finished writing is on every device.");
  await box.fill("I would make the prices larger, and");
  const phone = await browser.newContext({ viewport: { width: 390, height: 780 } });
  const other = await phone.newPage();
  await signIn(other);
  await open(other, `chat/c/${channel}`);
  await expect(other.getByRole("textbox", { name: "Write to new-look" })).toHaveValue("I would make the prices larger, and");
  await phone.close();

  await box.fill("Good morning. Today we open.");
  await page.getByRole("button", { name: "Send later" }).click();
  await page.getByRole("menuitem", { name: "Tomorrow at 9" }).click();
  await expect(box).toHaveValue("");
  await expect(says(page, "Today we open")).toHaveCount(0);
  await page.locator(".chat-side").getByRole("link", { name: /Scheduled/ }).click();
  await expect(page.getByText("Good morning. Today we open.")).toBeVisible();
  await say(page, "And this one waits until tomorrow at nine.");
});

test("whoever thinks better of a decision asks again, and the old answer stays", async ({ page, request }) => {
  const sam = Agent.owner(request);
  const { id: channel } = await sam.use("chat_create_channel", { name: "opening-hours", purpose: "When we are there" });
  await sam.use("decisions_ask", { conversation: `channel:${channel}`, question: "Do we open on Sundays?", options: [{ label: "Yes" }, { label: "No", consequence: "Customers wait until Monday" }] });
  await signIn(page);
  await open(page, `chat/c/${channel}`);
  const cards = page.getByRole("group", { name: "Decision" });
  await cards.getByRole("button", { name: /^No/ }).click();
  await expect(cards).toContainText("Decided: No");
  await cards.getByRole("button", { name: "Ask again" }).click();
  const form = page.getByRole("dialog", { name: "Ask again" });
  // What was asked before is there to change.
  await expect(form.getByLabel("Option 2", { exact: true })).toHaveValue("No");
  await form.getByLabel("Question").fill("Do we open on Sundays in December?");
  await form.getByRole("button", { name: "Ask", exact: true }).click();
  await expect(cards).toHaveCount(2);
  await expect(cards.first()).toContainText("Decided: No");
  await expect(cards.last()).toContainText("Waits for an answer");
  await expect(cards.last().getByRole("link", { name: /Do we open on Sundays\?/ })).toBeVisible();
  await cards.last().getByRole("button", { name: /^Yes/ }).click();
  await expect(cards.last()).toContainText("Decided: Yes");
  await expect(cards.first()).toContainText("Decided: No");
});
