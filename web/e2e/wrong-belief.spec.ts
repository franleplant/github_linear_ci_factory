// Several agents took the same for granted, and it is wrong. Someone says so once, beside the guess on a change that
// merged, and sees on one page what came of each.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("a wrong guess is corrected once, for all that rests on it", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "rowan-yard", name: "Rowan yard", visibility: "organization" });
  const ines = await member(browser, "Ines Rowan");
  await boss.use("access_give", { place: "team:rowan-yard", to: { member: ines.id }, level: "manage" });
  const code = await Code.create(boss, "rowan-till", { "till.md": "Till\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: ines.id }, level: "write" });
  const join = async (name: string) => {
    const a = await Agent.join(request, name, "rowan-yard");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: a.id }, level: "write" });
    await boss.use("access_add_to_team", { team: "rowan-yard", member: a.id });
    return a;
  };
  const [one, two] = [await join("Rowan one"), await join("Rowan two")];
  const guess = "Berries are sold by the whole basket.";
  const ticket = async (title: string) => (await boss.use("tickets_create", { team: "rowan-yard", title, unrelated: true })).id as string;
  const offer = async (agent: Agent, branch: string, title: string, merge: boolean, assumed = guess) => {
    code.fetch();
    const head = code.push(branch, { [`${branch}.ts`]: "1\n" }, title, "origin/main", { token: agent.token, email: "rowan@example.com" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "As asked.", closes: [await ticket(`${title}, please`)], unsure: { assumed: [assumed] } });
    if (merge) await boss.use("pulls_merge", { pull: pull.id, head });
    return pull.id as number;
  };
  const sum = await offer(one, "sum", "Add up the berries", true);
  await offer(two, "label", "Print the label", true, "The berries are sold by the whole basket.");
  const stock = await offer(two, "stock", "Count what is left", false);
  const bill = await ticket("Write the receipt");
  const held = await one.use("tickets_claim", { ticket: bill });
  await one.use("tickets_note", { ticket: bill, epoch: (held.ticket ?? held).hold.epoch, progress: "Half.", assumed: [guess] });

  const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
  await context.addCookies(ines.cookies);
  const page = await context.newPage();
  await open(page, `pulls/${sum}`);
  await page.getByRole("button", { name: "Correct it" }).click();
  const form = page.getByRole("dialog");
  for (const title of ["Add up the berries", "Print the label", "Count what is left", "Write the receipt"]) await expect(form.getByRole("checkbox", { name: title })).toBeChecked();
  // Where it was said in other words, those are there to read.
  await expect(form.getByText("The berries are sold by the whole basket.")).toBeVisible();
  const right = "Berries are sold by weight.";
  await form.getByRole("textbox", { name: "What holds instead" }).fill(right);
  await expect(form.getByLabel("Who hears it before they begin from now on")).toHaveValue(/team/);
  // One is left out for now.
  await form.getByRole("checkbox", { name: "Print the label" }).uncheck();
  await form.getByRole("button", { name: "Put 3 right" }).click();
  await expect(form).toBeHidden();
  await expect(page.getByText("Turned out wrong after it merged")).toBeVisible();

  await open(page, "agents/rules");
  await page.getByRole("link", { name: right }).click();
  const came = page.locator("section").filter({ has: page.getByRole("heading", { name: "What came of it" }) }).last();
  await expect(came.getByRole("listitem").filter({ hasText: "Add up the berries" })).toContainText("To be repaired");
  await expect(came.getByRole("listitem").filter({ hasText: "Count what is left" })).toContainText("Sent back");
  await expect(came.getByRole("listitem").filter({ hasText: "Write the receipt" })).toContainText("Told");
  const left = page.locator("section").filter({ has: page.getByRole("heading", { name: "Still rests on it" }) }).last();
  await left.getByRole("button", { name: "Put 1 right" }).click();
  await expect(came.getByRole("listitem")).toHaveCount(4);
  await expect(page.getByRole("heading", { name: "Still rests on it" })).toHaveCount(0);

  // Nobody is asked whether what they just said is still wanted.
  await open(page, `pulls/${stock}`);
  await expect(page.getByText("Corrected, and waits on its author")).toBeVisible();
  await expect(page.getByText("What it is for changed")).toHaveCount(0);
  await page.goBack();

  // The agent at work reads what the ticket asks for now, writes that down, and the page says so.
  const now = await one.use("tickets_context", { ticket: bill });
  expect(JSON.stringify(now)).toContain(right);
  await one.use("tickets_note", { ticket: bill, epoch: (held.ticket ?? held).hold.epoch, progress: "By weight now." });
  await expect(came.getByRole("listitem").filter({ hasText: "Write the receipt" })).toContainText("Heard it");
  await context.close();
});
