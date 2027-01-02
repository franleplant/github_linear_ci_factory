// An agent rewrote what a person had asked for, and another one built that. The person sees it and has their words back.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("a person has back what an agent made of their ticket", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "yarrow-yard", name: "Yarrow yard", visibility: "organization" });
  const yara = await member(browser, "Yara Yarrow");
  await boss.use("access_give", { place: "team:yarrow-yard", to: { member: yara.id }, level: "manage" });
  const code = await Code.create(boss, "yarrow-till", { "price.ts": "2\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: yara.id }, level: "write" });
  const join = async (name: string) => {
    const a = await Agent.join(request, name, "yarrow-yard");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: a.id }, level: "write" });
    return a;
  };
  const [rewrites, builds] = [await join("Yarrow one"), await join("Yarrow two")];

  const context = await browser.newContext({ viewport: { width: 390, height: 844 } });
  await context.addCookies(yara.cookies);
  const page = await context.newPage();
  const asked = { title: "Give yarrow money back", description: "Up to 50 euros without asking.\n\nOn the same day.", criteria: ["Up to 50 euros", "On the same day"] };
  const made = await context.request.post("/api/v1/acme/tickets.create", { data: { team: "yarrow-yard", unrelated: true, ...asked } });
  const ticket = (await made.json()).output.id as string;

  await rewrites.use("tickets_update", { ticket, description: "Any amount without asking.\n\nOn the same day.", criteria: ["Any amount", "On the same day"] });
  const head = code.push("yarrow-back", { "back.ts": "Infinity\n" }, "Give any yarrow amount back", "origin/main", { token: builds.token, email: "yarrow@example.com" });
  const { pull } = await builds.use("pulls_create", { repo: code.id, branch: "yarrow-back", title: "Give any yarrow amount back", description: "Any amount.", closes: [ticket], unsure: {} });
  await expect(builds.use("pulls_merge", { pull: pull.id, head })).rejects.toThrow(/An agent or a program changed what a person had asked for/);

  // The inbox asks them, and the pull request says it where they would decide about it.
  await open(page, "home");
  await page.getByText("Give yarrow money back").first().click();
  await expect(page.getByText("An agent or a program changed what you asked for here.").first()).toBeVisible();
  await open(page, `pulls/${pull.id}`);
  const there = page.getByRole("region", { name: "What an agent changed" });
  await expect(there.getByRole("link", { name: "Give yarrow money back" })).toBeVisible();

  await open(page, `tickets/t/${ticket}`);
  const changed = page.getByRole("region", { name: "What an agent changed" });
  await expect(changed.getByText("Yara Yarrow")).toBeVisible();
  // What changed is one press away, and nothing is wider than the phone.
  await expect(changed.locator("del")).toHaveCount(0);
  await changed.getByRole("button", { name: "See what changed" }).click();
  await expect(changed.locator("del").first()).toContainText("Up to 50 euros");
  await expect(changed.locator("ins").first()).toContainText("Any amount");
  expect(await changed.evaluate((e) => [...e.querySelectorAll("*")].every((x) => x.getBoundingClientRect().right <= window.innerWidth))).toBe(true);
  await changed.getByRole("button", { name: "Put it back" }).click();
  await expect(changed).toHaveCount(0);
  const now = (await boss.use("tickets_get", { ticket })).ticket;
  expect(now.description).toBe(asked.description);
  expect(now.criteria.map((c: { text: string }) => c.text)).toEqual(asked.criteria);
  // The work was made for the other words, and the ticket says so.
  await expect(page.getByText("The work began before that. Someone should say whether it still fits.")).toBeVisible();

  // Every change can be read later.
  await page.getByText("History", { exact: true }).click();
  await page.locator(".history").getByRole("button", { name: "See what changed" }).last().click();
  await expect(page.locator(".history ins").first()).toContainText("Any amount");

  // This time they agree, and nobody is asked any more.
  await rewrites.use("tickets_update", { ticket, criteria: ["Up to 50 euros", "On the next day"] });
  await open(page, `tickets/t/${ticket}`);
  await changed.getByRole("button", { name: "See what changed" }).click();
  await changed.getByRole("button", { name: "Keep the change" }).click();
  await expect(changed).toHaveCount(0);
  expect((await boss.use("tickets_get", { ticket })).reworded ?? null).toBeNull();
  await context.close();
});
