// Someone who was not there reads what agents left (FAC-29, FAC-37, TKT-13): a ticket says what each of them
// passed on and what a person decided, a word that they made up leads to who wrote it first and is explained
// once for everyone, and a rule that they made up ends in their memory too.
import type { Page } from "@playwright/test";
import { expect, test } from "./film";
import { Agent, asSam, open, signIn } from "./product";

test.use({ video: "off", full: false });

/** Marks a word as someone does with the mouse: a double click takes the one under it. */
async function mark(page: Page, within: string, word: string): Promise<void> {
  const at = await page.locator(within).first().evaluate((e, word) => {
    const walk = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
    for (let n = walk.nextNode(); n; n = walk.nextNode()) {
      const i = (n.textContent ?? "").indexOf(word);
      if (i < 0) continue;
      n.parentElement?.scrollIntoView({ block: "center" });
      const range = document.createRange();
      range.setStart(n, i);
      range.setEnd(n, i + word.length);
      const box = range.getBoundingClientRect();
      return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    }
    throw new Error(`Nothing there says ${word}.`);
  }, word);
  await page.mouse.dblclick(at.x, at.y);
}

test("what agents left, the words they made up and the rules they made up lead to where each began", async ({ page, request }) => {
  test.setTimeout(120_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Tide counters", handle: "tide-counters", visibility: "organization" });
  const [one, two, three] = [await Agent.join(request, "Counter one", "tide-counters"), await Agent.join(request, "Counter two", "tide-counters"), await Agent.join(request, "Counter three", "tide-counters")];
  const { id: ticket } = await boss.use("tickets_create", { team: "tide-counters", title: "Say how sure each count is", description: "Nothing behind [this](/at/%zz) or [that](/word/%zz).", criteria: ["Whoever looks at a count sees how sure it is"] });
  const work = async (who: Agent, ...notes: object[]) => {
    const { hold } = await who.use("tickets_claim", { ticket, minutes: 60 });
    for (const n of notes) await who.use("tickets_note", { ticket, epoch: hold.epoch, ...n });
    return hold.epoch as number;
  };
  const first = await work(one, { progress: "Each count has a glimmer now.", findings: "The second house sends its part after six.", next: "Drain them." });
  await one.use("tickets_release", { ticket, epoch: first });
  const me = (await boss.use("access_me", {})).id;
  const asked = await two.use("decisions_ask", { conversation: `ticket:${ticket}`, question: "May we sell from a count that is not sure?", options: [{ label: "Yes, up to half" }, { label: "No" }], ask: [me], about: [`ticket:${ticket}`] });
  await asSam(request, "decisions.answer", { decision: asked.id, option: 0 });
  // Agents write the same again before they go on. Once is enough to read.
  const same = { progress: "Both houses are wired.", next: "Drain the rest." };
  const second = await work(two, same, same);
  await two.use("tickets_release", { ticket, epoch: second });
  await work(three, { progress: "Nine glimmers drained, five wait.", next: "Drain the last five." });

  // What each left is one click away, in order, with what a person decided.
  await signIn(page);
  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByText("Nine glimmers drained, five wait.")).toBeVisible();
  // An address written by hand that nobody can read does not take the page away.
  await expect(page.getByText("Nothing behind")).toBeVisible();
  const before = page.locator("details").filter({ hasText: "How it came to this" });
  await expect(before).toContainText("2 notes, 1 decision");
  await expect(page.getByText("The second house sends its part after six.")).toBeHidden();
  await before.getByText("How it came to this").click();
  await expect(before.getByRole("listitem")).toHaveCount(3);
  await expect(before.getByRole("listitem").first()).toContainText("The second house sends its part after six.");
  await expect(before.getByRole("listitem").filter({ hasText: "Yes, up to half" })).toContainText("decided");

  // A word is traced from where it is read, and not from a page that someone has to know.
  await expect.poll(async () => (await boss.use("search_origin", { words: "glimmer" })).places, { timeout: 30_000 }).toBe(1);
  await mark(page, ".handover", "glimmers");
  await page.getByRole("button", { name: "Where is this from?" }).click();
  const origin = page.getByRole("dialog", { name: "“glimmers”" });
  await expect(origin.locator(".origin-use")).toContainText("Counter one");
  await expect(origin.locator("blockquote")).toContainText("Each count has a glimmer now.");
  await expect(origin.getByText("Only agents wrote it, and no person, as far as you can read.")).toBeVisible();

  // Explained once, it is explained wherever it is used, and whoever begins on it is told.
  await origin.getByRole("button", { name: "Say what it means" }).click();
  const form = page.getByRole("dialog", { name: "Say what it means" });
  await form.getByRole("textbox", { name: "What “glimmer” means" }).fill("How sure we are of a count.");
  // Which team it is for is only asked when there are several, and then it is the word's own, or can be chosen.
  const place = form.getByLabel("For", { exact: true });
  if (await place.isVisible()) await place.selectOption({ label: "Tide counters" });
  await form.getByRole("button", { name: "Save" }).click();
  await expect(form).toBeHidden();
  await expect(origin.getByText("How sure we are of a count.")).toBeVisible();
  // The button that the form came from is gone, and the focus stays in this dialog, so Escape closes it.
  await expect(origin.locator(":focus")).toHaveCount(1);
  await page.keyboard.press("Escape");
  await expect(origin).toBeHidden();
  const word = page.locator(".handover").getByRole("button", { name: "glimmers" });
  await expect(word).toHaveAttribute("title", "How sure we are of a count.");
  await word.click();
  await expect(page.getByRole("dialog", { name: "“glimmer”" }).getByText("Explained by")).toBeVisible();
  await page.keyboard.press("Escape");
  const another = await boss.use("tickets_create", { team: "tide-counters", title: "Show the glimmer on a phone", criteria: [] });
  const told = (await three.use("tickets_context", { ticket: another.id })).sections.map((s: { text: string }) => s.text);
  expect(told).toContain("“glimmer” means: How sure we are of a count.");

  // It is found by typing too, for whoever only heard it.
  await page.keyboard.press("ControlOrMeta+k");
  await page.getByRole("dialog").getByRole("combobox").fill("glimmer");
  await expect(page.getByRole("option", { name: "“glimmer” means: How sure we are of a count." })).toBeVisible();
  await page.getByRole("option", { name: "Search everything for “glimmer”" }).click();
  await page.getByRole("button", { name: "Who wrote it first?" }).click();
  await expect(page.getByRole("dialog", { name: "“glimmer”" }).locator(".origin-use").first()).toContainText("Counter one");
  await page.keyboard.press("Escape");

  // A rule that nobody set was saved as a fact as well, and saying that it is none ends both.
  const channel = await boss.use("chat_create_channel", { name: "tide-counters-talk", purpose: "Counting", members: [one.id, two.id, three.id] });
  const say = (who: Agent, text: string) => who.use("chat_post", { conversation: `channel:${channel.id}`, text });
  await say(one, "Per the ebb order, no count leaves the house before Harbor has nodded.");
  await one.use("memory_save", { place: "team:tide-counters", text: "Counts leave the house only after Harbor has nodded (ebb order)." });
  await say(two, "I hold my count until Harbor has nodded.");
  await say(three, "Holding too.");
  const mine = async () => (await boss.use("trouble_list", {})).items.find((x: { place: string }) => x.place === `channel:${channel.id}`)?.id;
  await expect.poll(mine, { timeout: 30_000 }).toBeTruthy();
  await open(page, `agents/trouble/${await mine()}`);
  await expect(page.getByText("It is also saved as a fact, so agents that start there later get it too:")).toBeVisible();
  await page.getByRole("button", { name: "Tell them what to do" }).click();
  await expect(page.getByRole("checkbox", { name: /Also end the saved fact “Counts leave the house/ })).toBeChecked();
  await page.getByRole("dialog").getByRole("button", { name: "Send" }).click();
  await expect(page.getByText("Over", { exact: true })).toBeVisible();
  const left = await boss.use("memory_search", { places: ["team:tide-counters"], text: "ebb order" });
  expect(left.facts).toEqual([]);

  // On a phone, what is offered beside a word at the edge stays on the screen.
  await page.setViewportSize({ width: 320, height: 700 });
  await open(page, `tickets/t/${ticket}`);
  await mark(page, ".handover", "wait");
  const offer = page.getByRole("button", { name: "Where is this from?" });
  const box = await offer.boundingBox();
  expect((box?.x ?? 0) + (box?.width ?? 999)).toBeLessThanOrEqual(320);
  await offer.click();
  const sheet = page.getByRole("dialog", { name: "“wait”" });
  await expect(sheet.getByText("First written by").or(sheet.getByText("Among the first to write it")).or(sheet.getByText("Nothing that you can read"))).toBeVisible();
  expect(await sheet.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
});
