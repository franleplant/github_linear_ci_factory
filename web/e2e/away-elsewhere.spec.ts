import { createHash, randomBytes } from "node:crypto";
import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("whoever stands in for someone also decides about their agents that work elsewhere", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "bell-tower", name: "Bell tower" });
  const [runa, olaf] = [await member(browser, "Runa Falk"), await member(browser, "Olaf Brink")];
  for (const { id } of [runa, olaf]) await owner.use("access_give", { place: "team:bell-tower", to: { member: id }, level: "write" });
  const ringer = await Agent.join(request, "Bell ringer", "bell-tower", "Rings the bells");
  await owner.use("access_set_sponsor", { agent: ringer.id, sponsor: { member: runa.id } });
  await page.context().addCookies(runa.cookies);
  const runas = async (operation: string, data: object) => {
    const did = await page.request.post(`/api/v1/${org}/${operation}`, { data });
    expect(did.ok(), await did.text()).toBe(true);
  };
  const secret = randomBytes(32).toString("hex");
  const asks = async () => (await request.post(`/api/v1/${org}/tickets.list`, { headers: { authorization: `Bearer ${secret}` }, data: { team: "bell-tower" } })).ok();
  await runas("access.add_token", { name: "Tower clock", hash: createHash("sha256").update(secret).digest("hex"), member: ringer.id, expires: Date.now() + 6000 });
  expect(await asks()).toBe(true);
  await runas("decisions.stand_in", { to: olaf.id, until: Date.now() + 86_400_000 });
  for (let i = 0; i < 4; i++) await expect(ringer.use("access_create_team", { handle: "bells", name: "Bells" })).rejects.toThrow();
  await expect.poll(asks, { timeout: 20_000 }).toBe(false);

  await page.context().addCookies(olaf.cookies);
  await open(page, "home");
  await say(page, "Runa is away, and Olaf answers for them. What came for her agent is in his inbox now.");
  await look(page);
  await page.getByRole("link", { name: "The access token of Bell ringer ran out" }).click();
  await expect(page.getByText(/You decide this for Runa Falk\./)).toBeVisible();
  await say(page, "Its access token ran out. Olaf keeps it, so the agent goes on with the same secret.");
  await page.getByRole("button", { name: "Keep for three months" }).click();
  await expect.poll(asks).toBe(true);

  await open(page, "home");
  await page.getByRole("link", { name: "Bell ringer kept trying what it was refused" }).click();
  await expect(page.getByText(/You decide this for Runa Falk\./)).toBeVisible();
  await say(page, "It also kept trying something that it may not do. Olaf looks at it and decides.");
  await page.getByRole("button", { name: "Decide", exact: true }).first().click();
  const decide = page.getByRole("dialog");
  await decide.getByLabel("What was it?").selectOption("harmless");
  await decide.getByRole("textbox").first().fill("It thought that each bell needs a team.");
  await decide.getByRole("button", { name: "Decide" }).click();
  await expect(decide).toBeHidden();

  await page.context().addCookies(runa.cookies);
  await open(page, "home/away");
  const decided = page.getByRole("list", { name: "Decided without you" });
  await expect(decided.getByRole("listitem").filter({ hasText: "Kept with the same secret." })).toHaveCount(1);
  await expect(page.getByRole("listitem").filter({ hasText: "Someone looked, and nothing was wrong." }).filter({ hasText: "Olaf Brink" })).toHaveCount(1);
  await expect(decided.getByText("Olaf Brink").first()).toBeVisible();
  await say(page, "When Runa is back, she reads what was decided, and by whom.");
  await look(page);
});
