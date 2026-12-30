import { createHash, randomBytes } from "node:crypto";
import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("one press keeps the access tokens of all agents that a person answers for", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "poster-wall", name: "Poster wall" });
  const ilse = await member(browser, "Ilse Tamm");
  await owner.use("access_give", { place: "team:poster-wall", to: { member: ilse.id }, level: "write" });
  await page.context().addCookies(ilse.cookies);
  const robots: { name: string; secret: string }[] = [];
  for (const name of ["Poster printer", "Poster hanger"]) {
    const { id } = await owner.use("access_add_member", { name, kind: "agent" });
    await owner.use("access_give", { place: "team:poster-wall", to: { member: id }, level: "write" });
    await owner.use("access_set_sponsor", { agent: id, sponsor: { member: ilse.id } });
    const secret = randomBytes(32).toString("hex");
    const hash = createHash("sha256").update(secret).digest("hex");
    // They end while the script runs. Days before the end are in the tests with a clock that is moved.
    const made = await page.request.post(`/api/v1/${org}/access.add_token`, { data: { name: `${name} at work`, hash, member: id, expires: Date.now() + 6000 } });
    expect(made.ok(), await made.text()).toBe(true);
    robots.push({ name, secret });
  }
  const asks = async (secret: string) => {
    const answer = await request.post(`/api/v1/${org}/tickets.list`, { headers: { authorization: `Bearer ${secret}` }, data: { team: "poster-wall" } });
    return answer.ok() ? "let in" : ((await answer.json()) as { message: string }).message;
  };
  for (const r of robots) expect(await asks(r.secret)).toBe("let in");
  for (const r of robots) await expect.poll(() => asks(r.secret), { timeout: 20_000 }).toContain("This access token ran out.");

  await open(page, "home");
  const line = page.getByRole("link", { name: "The access tokens of 2 agents ran out" });
  await say(page, "Two agents work in programs of their own, and their access tokens ended. Ilse answers for both.");
  await line.click();
  const need = page.getByRole("article", { name: "The access tokens of 2 agents ran out" });
  for (const r of robots) await expect(need.getByText(`${r.name}, ${r.name} at work: ran out`)).toBeVisible();
  await look(page);
  await say(page, "One press keeps both. Their secret stays the same, so nobody has to change the programs.");
  await need.getByRole("button", { name: "Keep for three months" }).click();
  for (const r of robots) await expect.poll(() => asks(r.secret)).toBe("let in");
  await open(page, "home");
  await expect(line).toBeHidden();
});
