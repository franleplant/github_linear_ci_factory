import { randomBytes } from "node:crypto";
import { type IncomingHttpHeaders, createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { expect, look, say, test } from "./film";
import { Agent, open, signIn, goTo } from "./product";

test("a person watches agents work, with who did what and how, and never presses reload", { tag: "@film" }, async ({ page, request }) => {
  const mark = randomBytes(3).toString("hex");
  await signIn(page);
  await goTo(page, "Activity");
  await page.getByRole("navigation", { name: "Which activity" }).getByRole("link", { name: "Agents" }).click();
  await say(page, "Sam keeps this page open. It shows what agents do in the organization, as they do it.");

  await Agent.owner(request).use("access_create_team", { name: "Core", handle: "core" }).catch(() => undefined);
  const agent = await Agent.join(request, `Scout ${mark}`, "core");
  const title = `Find slow queries ${mark}`;
  const told = page.getByRole("list", { name: "Activity" }).getByRole("listitem").filter({ has: page.getByRole("link", { name: title }) });
  await say(page, "Elsewhere, an agent writes down a ticket over MCP.");
  const ticket = await agent.use("tickets_create", { team: "core", title });
  await expect(told.first()).toContainText(`Scout ${mark}`);
  await expect(told.first()).toContainText("added it");
  await expect(told.first()).toContainText("over MCP");
  await look(page);
  await say(page, "Then it claims the ticket and starts.");
  const held = await agent.use("tickets_claim", { ticket: ticket.id });
  await expect(told.filter({ hasText: "claimed it" }).first()).toBeVisible();
  await look(page);
  await agent.use("tickets_note", { ticket: ticket.id, epoch: held.hold.epoch, progress: "Two queries take longer than a second." });
  await expect(told.filter({ hasText: "wrote a note" }).first()).toBeVisible();
  await say(page, "Every line leads to the work itself, which is just as current.");
  await page.getByRole("link", { name: title }).first().click();
  await expect(page.getByText("Two queries take longer than a second.")).toBeVisible();
  await agent.use("tickets_finish", { ticket: ticket.id, epoch: held.hold.epoch });
  await expect(page.locator("header").getByText("Done", { exact: true })).toBeVisible();
  await page.screenshot({ path: "../evidence-out/watching.png" });

  // What people do is told apart, and older pages can be reached.
  await open(page, "activity/people");
  await expect(page.getByRole("list", { name: "Activity" })).toBeVisible();
  // Sam added the agent, and that is here, in a sentence about it. What the agent did is not.
  await expect(page.getByRole("list", { name: "Activity" }).getByRole("listitem").filter({ has: page.getByRole("link", { name: `Scout ${mark}` }) }).first()).toContainText("added");
  await expect(page.getByRole("list", { name: "Activity" }).getByRole("link", { name: title })).toHaveCount(0);
});

test("a person connects another service, and sees a request that did not arrive and sends it again", { tag: "@film" }, async ({ page, request }) => {
  // Another service, which can be out of order.
  let works = true;
  const got: { headers: IncomingHttpHeaders; body: string }[] = [];
  const service = createServer((q, r) => {
    let body = "";
    q.on("data", (d) => (body += d));
    q.on("end", () => {
      if (works) got.push({ headers: q.headers, body });
      r.writeHead(works ? 204 : 503).end();
    });
  });
  await new Promise<void>((ready) => service.listen(0, "127.0.0.1", ready));
  const url = `http://127.0.0.1:${(service.address() as AddressInfo).port}/plumbline`;
  try {
    await signIn(page);
    await goTo(page, "Outgoing requests");
    await say(page, "Sam's own website should know when a team is created.");
    await page.getByRole("button", { name: "New outgoing address" }).first().click();
    await page.getByRole("textbox", { name: "Name" }).fill("Our site");
    await page.getByRole("textbox", { name: "Web address" }).fill(url);
    await page.getByRole("textbox", { name: "Only these events" }).fill("team.created");
    await page.getByRole("button", { name: "Add address" }).click();
    await expect(page.getByRole("heading", { name: "Our site" })).toBeVisible();

    await say(page, "First a test, to see whether requests arrive.");
    await page.getByRole("button", { name: "Send a test" }).click();
    const first = page.getByRole("list", { name: "Requests" }).getByRole("listitem").first();
    await expect(first).toContainText("Arrived");
    expect(got.length).toBe(1);
    expect(got[0]?.headers["webhook-signature"]).toMatch(/^v1a,/);

    await say(page, "It does. Then the website breaks, just before someone creates a team.");
    works = false;
    await Agent.owner(request).use("access_create_team", { name: "Website", handle: "website" });
    await expect(first).toContainText("A team was created.");
    await expect(first).toContainText("Trying again");
    await first.getByRole("link").click();
    await expect(page.getByText("It answered with status 503.")).toBeVisible();
    await say(page, "Plumbline says what went wrong, shows exactly what it sent, and keeps trying by itself.");
    await page.screenshot({ path: "../evidence-out/outgoing.png" });

    works = true;
    await say(page, "The website is repaired. Sam does not want to wait for the next attempt.");
    await page.getByRole("button", { name: "Send again" }).click();
    await expect(page.getByText("It arrived.", { exact: true })).toBeVisible();
    expect(got.length).toBe(2);
    const [one, two] = got;
    expect(two?.headers["webhook-id"]).not.toBe(one?.headers["webhook-id"]);
    expect(JSON.parse(two?.body ?? "{}").type).toBe("team.created");

    await page.getByRole("navigation", { name: "Where this is" }).getByRole("link", { name: "Our site" }).click();
    await page.getByRole("button", { name: "Stop sending" }).click();
    await expect(page.locator("header").getByText("Stopped", { exact: true })).toBeVisible();
    await say(page, "Sending can be stopped at any time, and started again.");
  } finally {
    service.close();
  }
});
