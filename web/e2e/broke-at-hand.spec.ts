// Something went wrong for customers after a version went out, and agents made most of what is in it. The
// ticket names the version and the change that is the likely one, with why. Two presses take it back, and
// those who reported it can be told once the repair is there (CI-13, PLAN-17, PR-16).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

const RELEASE = `name = "Release the kiosk"
on = [{ by_hand = true }]

[may]
deploy = ["production"]

[[steps]]
id = "out"
name = "The kiosk"
run = "echo out"
deploy = { to = "production", parts = [100], minutes = 0, healthy = "true" }
`;

test("a fault that customers report leads to the change that brought it, and out again", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Kiosk makers", handle: "kiosk-makers", visibility: "organization" });
  const code = await Code.create(boss, "kiosk-till", { "pay.ts": "export const fee = 0;\n", ".forge/critical": "pay.ts -- Money goes through here\n" });
  const place = `repo:${code.id}`;
  await boss.use("customers_save", { name: "Lantern Inn", email: "desk@lantern-inn.example" });
  const ylva = await member(browser, "Ylva Brandt");
  for (const at of [place, "team:kiosk-makers", "customers"]) await asSam(request, "access_give", { place: at, to: { member: ylva.id }, level: "manage" });
  await page.context().clearCookies();
  await page.context().addCookies(ylva.cookies);
  const as = async (op: string, data: object) => {
    const said = await page.request.post(`/api/v1/acme/${op}`, { data });
    expect(said.ok(), await said.text()).toBe(true);
    return (await said.json()).output;
  };
  await as("targets.set", { place, name: "production", policy: { approvals: 0, own: true, branches: ["main"] } });
  const { id: workflow } = await as("workflows.save", { place, text: RELEASE });
  await as("workflows.turn_on", { workflow });
  const machine = await Machine.attach(boss, code);
  const head = async () => (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
  const newest = async () => (await as("deployments.list", { place, target: "production" })).items[0];
  const release = async () => {
    const before = (await newest())?.id;
    await as("workflows.start", { workflow, contents: { repo: code.id, commit: await head() } });
    await machine.workUntil(async () => {
      const d = await newest();
      return d?.id !== before && d?.state === "live";
    });
  };
  await release();
  const agent = await Agent.at(request, "Kiosk helper", place);
  const land = async (n: number, title: string, description: string, files: Record<string, string>) => {
    code.fetch();
    const at = code.push(`kiosk-${n}`, files, title, await head(), { token: agent.token, email: "helper@kiosk.example" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch: `kiosk-${n}`, title, description, unsure: {} });
    await boss.use("pulls_merge", { pull: pull.id, head: at });
    return pull.id as number;
  };
  const fee = await land(1, "Take a fee for cards", "Adds the fee to the total when someone pays by card.", { "pay.ts": "export const fee = 0.02;\n" });
  await land(2, "Offer a dark look", "As it was asked.", { "look.css": "a{}\n" });
  await land(3, "Load pictures later", "As it was asked.", { "pictures.ts": "1\n" });
  await release();
  await as("code.create_release", { repo: code.id, tag: "v2.0.0", title: "Pictures", notes: "Pictures load later.", at: "main" });

  const { id: customer } = await as("customers.save", { name: "Copper Kettle", email: "tea@copper-kettle.example" });
  const { id: bug } = await as("tickets.create", { team: "kiosk-makers", title: "Card payments show the wrong total", type: "bug", unrelated: true });
  await as("customers.ask", { customer, text: "The total is too high by card.", matters: "blocking", said_in: "email", about: [`ticket:${bug}`] });

  await open(page, `tickets/t/${bug}`);
  await expect(page.getByRole("heading", { name: "1 customer reported this" })).toBeVisible();
  const may = page.locator("section").filter({ has: page.getByRole("heading", { name: "What may have brought it" }) }).last();
  const first = may.getByRole("listitem").first();
  await expect(first).toContainText("Take a fee for cards");
  await expect(first).toContainText("Kiosk helper");
  await expect(first).toContainText("Both speak of card and total.");
  await expect(first).toContainText("Money goes through here");
  await expect(first.getByRole("link", { name: "v2.0.0" })).toBeVisible();
  await expect(may.getByRole("button", { name: "Roll back" })).toBeVisible();
  await expect(may.getByText("Offer a dark look")).toBeHidden();
  await may.getByText("2 other changes went with it").click();
  await expect(may.getByText("Offer a dark look")).toBeVisible();

  // It says which one it was, and takes that back when it was another.
  await first.getByRole("button", { name: "It was this one" }).click();
  await expect(page.getByRole("heading", { name: "What brought it" })).toBeVisible();
  await expect(page.getByText(/Ylva Brandt said so/)).toBeVisible();
  await open(page, `pulls/${fee}`);
  await expect(page.getByText("Said to have brought")).toBeVisible();
  await page.getByRole("link", { name: "Card payments show the wrong total" }).filter({ visible: true }).first().click();
  await page.getByRole("button", { name: "It was another one" }).click();
  await expect(page.getByRole("heading", { name: "What may have brought it" })).toBeVisible();

  // Two presses propose the way back, and this ticket is what it is for.
  await page.getByRole("button", { name: "Revert" }).click();
  const form = page.getByRole("dialog");
  await expect(form.getByLabel("Why it has to go")).toHaveValue("Card payments show the wrong total");
  await form.getByRole("button", { name: "Revert" }).click();
  await expect(page.getByRole("heading", { name: "Revert: Take a fee for cards" })).toBeVisible();
  const back = Number(/pulls\/(\d+)/.exec(page.url())?.[1]);
  await open(page, `tickets/t/${bug}`);
  await expect(page.getByRole("heading", { name: "What brought it" })).toBeVisible();
  await expect(page.getByText("Being taken back")).toBeVisible();
  const { pull } = await as("pulls.get", { pull: back });
  await as("pulls.merge", { pull: back, head: pull.head });
  await expect(page.getByText("Taken back", { exact: true })).toBeVisible();

  // Whoever reported it hears once people have it, and in words that fit a fault.
  await open(page, `plans/customers/${customer}`);
  await expect(page.getByRole("heading", { name: "What to tell them" })).toHaveCount(0);
  await release();
  await page.reload();
  await expect(page.getByLabel("Message to Copper Kettle")).toHaveValue(/you told us about this:[\s\S]*It is fixed now\./);
});
