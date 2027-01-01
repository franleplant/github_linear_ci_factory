// An agent worked on a wrong idea. Whoever manages the team takes back what it did in one step, from the agent's page.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("a person takes back what an agent did on a wrong idea", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "myrtle-yard", name: "Myrtle yard", visibility: "organization" });
  const mona = await member(browser, "Mona Myrtle");
  await boss.use("access_give", { place: "team:myrtle-yard", to: { member: mona.id }, level: "manage" });
  const code = await Code.create(boss, "myrtle-till", { "price.ts": "2\n", "menu.ts": "cake\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: mona.id }, level: "write" });
  const join = async (name: string) => {
    const a = await Agent.join(request, name, "myrtle-yard");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: a.id }, level: "write" });
    return a;
  };
  const [wrong, other] = [await join("Myrtle one"), await join("Myrtle two")];
  const offer = async (agent: Agent, branch: string, title: string, files: Record<string, string>, merge = true, closes: string[] = []) => {
    code.fetch();
    const head = code.push(branch, files, title, "origin/main", { token: agent.token, email: "myrtle@example.com" });
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "In dollars.", closes, unsure: {} });
    if (merge) await boss.use("pulls_merge", { pull: pull.id, head });
  };
  const theirs = (await boss.use("tickets_create", { team: "myrtle-yard", title: "Offer a myrtle cake", unrelated: true })).id as string;
  await offer(wrong, "prices", "Show myrtle prices in dollars", { "price.ts": "2.2\n" });
  const own = (await wrong.use("tickets_create", { team: "myrtle-yard", title: "Put dollars on the myrtle menu", unrelated: true })).id as string;
  await offer(wrong, "menu", "Write dollars on the myrtle menu", { "menu.ts": "cake $2.20\n" }, true, [own]);
  await offer(other, "round", "Round myrtle prices", { "price.ts": "2.5\n" });
  await offer(wrong, "bills", "Print myrtle bills in dollars", { "bill.ts": "$\n" }, false);
  const made = (await wrong.use("tickets_create", { team: "myrtle-yard", title: "Order myrtle dollar bills", unrelated: true })).id as string;
  await wrong.use("tickets_cancel", { ticket: theirs, reason: "Not with dollars." });

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await context.addCookies(mona.cookies);
  const page = await context.newPage();
  await open(page, `agents/a/${wrong.id}`);
  await page.getByRole("button", { name: "Take back" }).click();
  const box = page.getByRole("dialog");
  await expect(box.getByRole("checkbox")).toHaveCount(6);
  // What somebody built on is named, with what was built, and cannot be chosen.
  await expect(box.getByRole("checkbox", { name: "Show myrtle prices in dollars" })).toHaveCount(0);
  await expect(box.getByRole("link", { name: "Round myrtle prices" })).toBeVisible();
  // Nothing is wider than the phone.
  expect(await box.evaluate((e) => [...e.querySelectorAll("a, label, p, select")].every((x) => x.getBoundingClientRect().right <= e.getBoundingClientRect().right))).toBe(true);

  // The ticket that a change finished goes along with it, unless it is left out.
  const [change, ticket] = [box.getByRole("checkbox", { name: "Write dollars on the myrtle menu" }), box.getByRole("checkbox", { name: "Put dollars on the myrtle menu" })];
  await change.check();
  await expect(ticket).toBeChecked();
  await ticket.uncheck();
  await expect(change).toBeChecked();
  await change.uncheck();

  // Nothing else is chosen for the reader.
  await expect(box.getByRole("checkbox", { checked: true })).toHaveCount(0);
  await box.getByRole("checkbox", { name: "All 5" }).check();
  await box.getByRole("textbox", { name: "Why" }).fill("We do not sell in dollars.");
  await box.getByRole("button", { name: "Take back 5" }).click();
  await expect(box.getByText("4 things are taken back.")).toBeVisible();
  await expect(box.getByRole("link", { name: "Revert: Write dollars on the myrtle menu" })).toBeVisible();
  await box.getByRole("button", { name: "Close" }).last().click();

  expect((await boss.use("tickets_get", { ticket: theirs })).ticket.status).not.toBe("cancelled");
  expect((await boss.use("tickets_get", { ticket: made })).ticket.status).toBe("cancelled");
  expect((await boss.use("tickets_get", { ticket: own })).ticket.status).toBe("cancelled");

  // The next time it says what is on its way, and offers nothing twice.
  await page.getByRole("button", { name: "Take back" }).click();
  await expect(box.getByText("On its way back, once these merge")).toBeVisible();
  await expect(box.getByRole("checkbox")).toHaveCount(0);
  await context.close();
});
