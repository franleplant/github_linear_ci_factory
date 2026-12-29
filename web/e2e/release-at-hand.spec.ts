// The day something goes to production: one person lets out what several agents made. What needs a close
// look comes first, how far it is is true at each moment, going back says what is not out, and customers
// hear that something is there only once it is (CI-13, PLAN-17).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

const release = (minutes: number) => `name = "Release the bakery"
on = [{ by_hand = true }]

[may]
deploy = ["production"]

[[steps]]
id = "out"
name = "The bakery"
run = "echo out"
deploy = { to = "production", parts = [10, 100], minutes = ${minutes}, healthy = "test ! -e broken || { echo 31 of 1200 orders failed; exit 1; }" }
`;

test("whoever releases sees what to look at first, how far it is, and what goes back, and customers hear when it is there", async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Bakery web", handle: "bakery-web", visibility: "organization" });
  const code = await Code.create(boss, "bakery-web", { "till.ts": "export const fee = 0;\n", ".forge/critical": "till.ts -- Money goes through here\n" });
  const place = `repo:${code.id}`;
  const ida = await member(browser, "Ida Holm");
  const { id: customer } = await boss.use("customers_save", { name: "Harbour Hotel", email: "desk@harbour.example" });
  for (const at of [place, "team:bakery-web", "customers"]) await asSam(request, "access_give", { place: at, to: { member: ida.id }, level: "manage" });
  await page.context().clearCookies();
  await page.context().addCookies(ida.cookies);
  const as = async (op: string, data: object) => {
    const said = await page.request.post(`/api/v1/acme/${op}`, { data });
    expect(said.ok(), await said.text()).toBe(true);
    return (await said.json()).output;
  };
  await as("targets.set", { place, name: "production", policy: { approvals: 1, own: true, branches: ["main"] } });
  const { id: workflow } = await as("workflows.save", { place, text: release(0) });
  await as("workflows.turn_on", { workflow });
  const machine = await Machine.attach(boss, code);
  const head = async () => (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
  const newest = async () => (await as("deployments.list", { place, target: "production" })).items[0];
  const start = async () => {
    const before = (await newest())?.id;
    await as("workflows.start", { workflow, contents: { repo: code.id, commit: await head() } });
    await expect.poll(async () => { const d = await newest(); return d?.id !== before && d?.state; }).toBe("approval");
    return newest();
  };
  const approve = (d: { id: string; contents: { commit: string } }) => as("deployments.approve", { deployment: d.id, commit: d.contents.commit, approve: true, why: "" });
  const first = await start();
  await approve(first);
  await machine.workUntil(async () => (await newest()).state === "live");

  const agents = [await Agent.at(request, "Oven helper", place), await Agent.at(request, "Till helper", place)];
  const change = async (n: number, ticket: string, title: string, files: Record<string, string>) => {
    const by = agents[n % 2]!;
    const { id } = await boss.use("tickets_create", { team: "bakery-web", title: ticket, unrelated: true });
    code.fetch();
    const at = code.push(`bake-${n}`, files, title, await head(), { token: by.token, email: "oven@bakery.example" });
    const { pull } = await by.use("pulls_create", { repo: code.id, branch: `bake-${n}`, title, description: "As it was asked.", closes: [id], unsure: {} });
    return { ticket: id, pull: pull.id, merge: () => boss.use("pulls_merge", { pull: pull.id, head: at }) };
  };
  const fee = await change(0, "A fee for cards", "Take a fee of 2 percent for cards", { "till.ts": "export const fee = 0.02;\n" });
  await fee.merge();
  const invoice = await change(1, "Invoices", "Let hotels pay by invoice", { "invoice.ts": "export const invoice = true;\n" });
  await as("customers.ask", { customer, text: "We cannot pay by card.", matters: "blocking", said_in: "elsewhere", about: [`ticket:${invoice.ticket}`] });
  await invoice.merge();

  // Merged is not there yet: nobody is told so, and the ticket and the customer's page say it.
  await open(page, `plans/customers/${customer}`);
  await expect(page.getByText("Not on production yet")).toBeVisible();
  await expect(page.getByRole("heading", { name: "What to tell them" })).toHaveCount(0);
  await open(page, `tickets/t/${invoice.ticket}`);
  await expect(page.getByText("Not on production yet")).toBeVisible();

  // Whoever has to agree sees first what needs a close look, and who waits.
  await as("workflows.save", { workflow, text: release(30) });
  const second = await start();
  await open(page, "home");
  await page.getByRole("link", { name: /The bakery to production/ }).filter({ visible: true }).first().click();
  await expect(page.getByText("It brings 2 changes. Look closely at 1 of them, because of critical code. Customers wait for 1 of them.")).toBeVisible();
  await open(page, `workflows/deployment/${second.id}`);
  const main = page.getByRole("article");
  await expect(main.getByRole("heading", { name: "Brings 2 changes" })).toBeVisible();
  const close = main.getByRole("list", { name: "Look closely" });
  await expect(close.getByRole("listitem")).toHaveCount(1);
  await expect(close).toContainText("Take a fee of 2 percent for cards");
  await expect(close).toContainText("Money goes through here");
  await expect(main.getByRole("list", { name: "The rest" })).toContainText("1 customer asked for it");
  await expect(page.getByRole("button", { name: "Put deployment first" })).toHaveCount(0);

  // A tenth has it, and it says so while its health is still to be looked at. Nobody has to wait for that.
  await page.getByRole("button", { name: "Approve deployment" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Approve deployment" }).click();
  await machine.work();
  await expect(page.locator(".facts").getByText("10% out")).toBeVisible();
  await expect(main.getByText(/10% have it. Its health is checked/)).toBeVisible();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole("button", { name: "Check now, then to everyone" }).click();
  await machine.work();
  await machine.work();
  await expect(main.getByText(/100% have it. Its health is checked/)).toBeVisible();
  await page.getByRole("button", { name: "Check now", exact: true }).click();
  await machine.workUntil(async () => (await newest()).state === "live");
  await expect(page.locator(".facts").getByText("Live").first()).toBeVisible();

  // Now it is there, so there is something to tell.
  await open(page, `plans/customers/${customer}`);
  await expect(page.getByText(/Live on production since/)).toBeVisible();
  await expect(page.getByRole("heading", { name: "What to tell them" })).toBeVisible();
  await open(page, `pulls/${invoice.pull}`);
  await expect(page.getByText(/Live on production since/)).toBeVisible();

  // Taken back by hand: the message goes, and no workflow is called broken because of it.
  await open(page, `workflows/deployment/${second.id}`);
  await page.getByRole("button", { name: "Roll back deployment" }).click();
  await page.getByRole("textbox", { name: "Reason" }).fill("Guests pay too much");
  await page.getByRole("dialog").getByRole("button", { name: "Roll back deployment" }).click();
  await machine.work();
  await expect(page.locator(".facts").getByText("Rolled back")).toBeVisible();
  await expect(main.getByRole("heading", { name: "2 changes are not out" })).toBeVisible();
  await open(page, `plans/customers/${customer}`);
  await expect(page.getByText("Not on production yet")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Send to/ })).toHaveCount(0);
  await open(page, "home");
  await expect(page.getByRole("heading", { level: 1, name: "Inbox" })).toBeVisible();
  await expect(page.getByText("Release the bakery")).toHaveCount(0);

  // One that goes back by itself says in the words of its check what was wrong.
  const broken = await change(2, "Remember guests", "Remember who came before", { broken: "yes\n" });
  await broken.merge();
  const third = await start();
  await approve(third);
  await machine.work();
  await as("deployments.promote", { deployment: third.id });
  await machine.workUntil(async () => (await newest()).state === "rolled_back");
  await open(page, "home");
  await page.getByRole("link", { name: /The bakery to production went back/ }).filter({ visible: true }).first().click();
  await expect(page.getByText(/31 of 1200 orders failed/).filter({ visible: true }).first()).toBeVisible();
});
