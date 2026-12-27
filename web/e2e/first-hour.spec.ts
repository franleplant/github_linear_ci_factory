// The first hour of an owner who starts with nothing (NAV-10): from an empty organization to an agent
// that works on a ticket, by what First steps says comes next.
import { randomBytes } from "node:crypto";
import type { Page } from "@playwright/test";
import { expect, test } from "./film";
import { Mind } from "./mind";
import { signIn } from "./product";

// What someone finds at first, without having asked to see everything.
test.use({ full: false });

const old = (title: string) => JSON.stringify({ id: "sl-1", title, status: "open", priority: 2, issue_type: "task", created_by: "wim", created_at: "2026-02-03T09:00:00Z", updated_at: "2026-02-03T09:00:00Z" });

/** The step that First steps says is next. */
const next = (page: Page) => page.locator('[aria-current="step"]');

test("an owner who starts with nothing is led from an import to an agent at work", async ({ page }) => {
  await signIn(page);
  const name = `sails-${randomBytes(3).toString("hex")}`;
  const post = async (where: string, op: string, input: object) => {
    const answer = await page.request.post(`/api/v1/${where}/${op}`, { data: input });
    expect(answer.ok(), await answer.text()).toBe(true);
    return (await answer.json()).output;
  };
  await post("-", "account.create_organization", { name, handle: name });
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "stuck", summary: "There is no code yet." }]] }));
  let provider: { id: string } | undefined;
  try {
    // An import needs a team, and there is none. So it makes one, and says so.
    await page.goto(`/${name}/`);
    await expect(next(page)).toContainText("Bring your code");
    await expect(page.locator(".start-do")).toHaveCount(1);
    await next(page).getByRole("link", { name: "Import", exact: true }).click();
    const form = page.getByRole("dialog");
    await expect(form.getByLabel("From")).toHaveValue("github");
    await expect(form.getByRole("link", { name: "Open GitHub" })).toHaveAttribute("href", /^https:\/\/github\.com\/settings\//);
    await form.getByLabel("From").selectOption({ label: "Beads" });
    await form.getByLabel("File", { exact: true }).setInputFiles({ name: "sails.jsonl", mimeType: "application/x-ndjson", buffer: Buffer.from(old("Mend the red sail")) });
    await expect(form.getByText("sails.jsonl")).toBeVisible();
    await expect(form.getByLabel("Into a new team")).toHaveValue(name);
    await form.getByLabel("Into a new team").fill("Sail makers");
    await form.getByRole("button", { name: "Read import" }).click();
    await expect(page.getByText("Ready to look at").first()).toBeVisible();
    await page.getByRole("button", { name: "Import", exact: true }).click();
    await expect(page.getByText("Imported", { exact: true }).first()).toBeVisible();
    // What came is one press away, and nothing leads to a list that is empty by now.
    await expect(page.getByRole("link", { name: "What was found" })).toHaveCount(0);
    await page.getByRole("link", { name: "Tickets", exact: true }).last().click();
    await expect(page.getByText("Mend the red sail").first()).toBeVisible();

    const repo = (await post(name, "code.create", { name: "sails" })).id as string;
    await page.goto(`/${name}/start`);
    await expect(next(page)).toContainText("Connect a model");
    provider = await post(name, "providers.connect", { kind: "compatible", name: "Models for sails", address: await mind.start(), models: [{ name: "sail-large", context: 100_000, output: 4000, costs: { input: 1, output: 5 } }] });

    // Whoever attaches a machine sees when it answers, and where its program comes from.
    await expect(next(page)).toContainText("Attach a machine");
    await next(page).getByRole("link", { name: "Attach a machine" }).last().click();
    await page.getByRole("button", { name: "Attach machine" }).click();
    await form.getByLabel("Name").fill("Loft");
    await form.getByRole("button", { name: "Attach machine" }).click();
    const runner = page.getByRole("alertdialog");
    await expect(runner.getByText("Waiting for it to answer")).toBeVisible();
    await expect(runner.getByRole("link", { name: "Where the runner program comes from" })).toHaveAttribute("href", "/help/guide/machines");
    const [, key, machine] = /RUNNER_KEY=(\w+) .* --machine (\w+)/.exec(await runner.locator("pre").innerText()) ?? [];
    await post(name, "machines.report", { machine, key, is: { system: "linux", processor: "x86_64", processors: 4, memory: 8192 } });
    await expect(runner.getByText("It answers, and can take work")).toBeVisible();
    await runner.getByRole("button", { name: "Done" }).click();

    await page.goto(`/${name}/start`);
    await expect(next(page)).toContainText("Test each change");
    await expect(next(page).getByRole("link", { name: "Set up checks" })).toHaveAttribute("href", new RegExp(`/workflows/all.*${repo}`));
    await post(name, "workflows.save", { place: `repo:${repo}`, on: true, text: 'name = "Seams"\non = [{ event = "branch.moved" }]\n[[steps]]\nid = "seams"\nrun = "true"\ncheck = "seams"\n' });

    // The agent that builds comes ready-made and turned on, and one is back here at once.
    await next(page).getByRole("link", { name: "Add Builder" }).click();
    await expect(form.getByLabel("Turn it on now")).toBeChecked();
    await form.getByRole("button", { name: "Add", exact: true }).click();
    await expect(next(page)).toContainText("Give it a ticket");
    await next(page).getByRole("button", { name: "Write a ticket for it" }).click();
    await expect(form.getByLabel(/^Assign to/)).toHaveCount(0);
    await form.getByLabel("Title").first().fill("Sew a pocket for the battens");
    await form.getByRole("button", { name: "Create ticket" }).click();
    // It begins without anything else, and its own change is what is left.
    await expect(next(page)).toContainText("Merge its change");
    await expect(next(page).getByRole("link", { name: /Ticket to pull request/ })).toBeVisible();
    expect((await post(name, "runs.list", {})).items).toHaveLength(1);
  } finally {
    if (provider) await post(name, "providers.disconnect", { provider: provider.id });
    await mind.stop();
  }
});

test("whoever has one team invites into it, and sees that it was sent", async ({ page }) => {
  await signIn(page);
  const name = `ropes-${randomBytes(3).toString("hex")}`;
  const made = await page.request.post("/api/v1/-/account.create_organization", { data: { name, handle: name } });
  expect(made.ok(), await made.text()).toBe(true);
  await page.goto(`/${name}/start`);
  await expect(page.getByRole("heading", { name: "First steps" })).toBeVisible();
  expect((await page.request.post(`/api/v1/${name}/access.create_team`, { data: { handle: "ropes", name: "Rope walk" } })).ok()).toBe(true);
  await page.getByRole("link", { name: /^People/ }).click();
  const form = page.getByRole("dialog");
  await expect(form.getByLabel("Team", { exact: true })).toHaveValue("ropes");
  await form.getByLabel("Email address").fill(`pia@${name}.example`);
  await form.getByRole("button", { name: "Send invitation" }).click();
  await page.getByRole("status", { name: "Messages" }).getByRole("link", { name: "Invitations" }).click();
  await expect(page.getByText(`pia@${name}.example`)).toBeVisible();
});
