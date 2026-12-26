// Many agents at the same code: one person sees who will collide before anything merges, says who goes
// first, and stops work that is done twice, and the agents hear of it (TKT-25, NAV-2, PR-13).
import { expect, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

const sock = (tail: string) => `export function tail(metres: number): number {\n  return ${tail};\n}\n`;

test("whoever leads agents says which of two changes goes first, and keeps one of two that do the same", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Windsock makers", handle: "windsock-makers", visibility: "organization" });
  const code = await Code.create(boss, "windsocks", { "tail.ts": sock("metres * 3") });
  const join = async (name: string) => {
    const agent = await Agent.join(request, name, "windsock-makers");
    await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
    return agent;
  };
  const begin = async (who: Agent, title: string): Promise<string> => {
    const { id } = await boss.use("tickets_create", { team: "windsock-makers", title, unrelated: true });
    await who.use("tickets_claim", { ticket: id });
    return id;
  };
  const propose = async (who: Agent, title: string, tail: string): Promise<{ pull: number; ticket: string; head: string }> => {
    const ticket = await begin(who, title);
    const branch = `${ticket}-tail`;
    const head = code.push(branch, { "tail.ts": sock(tail) }, title, "origin/main", { token: who.token, email: "sock@example.com" });
    const { pull } = await who.use("pulls_create", { repo: code.id, branch, title, description: "As it was asked.", closes: [ticket], unsure: {} });
    return { pull: pull.id, ticket, head };
  };
  const knotter = await join("Tail knotter");
  const bender = await join("Frame bender");
  const longer = await propose(knotter, "Make the tail longer", "metres * 4");
  const lighter = await propose(bender, "Weigh the tail in silk", "metres * silk");

  // Both agents see it over MCP, and Now says it to the person before either merges.
  const needs = async (who: Agent) => JSON.stringify((await who.use("home_show", {})).needs);
  await expect.poll(() => needs(knotter)).toContain("Two changes touch the same lines of tail.ts");
  expect(await needs(bender)).toContain("Two changes touch the same lines of tail.ts");
  await signIn(page);
  await open(page, "home");
  await page.getByRole("link", { name: /Two changes touch the same lines of tail\.ts/ }).click();
  const one = page.getByRole("article");
  await expect(one.getByRole("link", { name: "Weigh the tail in silk" })).toBeVisible();
  // The page of either says so before it is merged, with nothing opened first.
  await open(page, `pulls/${lighter.pull}`);
  const others = page.locator("section").filter({ has: page.getByRole("heading", { name: "Others work on the same" }) });
  await expect(others).toContainText("Both change tail.ts");
  await others.getByRole("button", { name: "The other goes in first" }).click();
  await expect(page.locator("#needed").getByText(`Pull request ${longer.pull} has to merge first.`)).toBeVisible();
  await expect(others).toHaveCount(0);
  await expect.poll(async () => JSON.stringify(await bender.use("inbox_list", {}))).toContain("it goes in first. This cannot merge before that");
  expect(await needs(bender)).not.toContain("Two changes touch the same lines");

  // Once the first is in, the second is told what is in its way.
  await knotter.use("pulls_merge", { pull: longer.pull, head: longer.head });
  await expect.poll(() => needs(bender)).toContain("in ways that do not go together");

  // Two at the same thing: one stays, and the other is closed as its duplicate.
  const winder = await join("Line winder");
  const reeler = await join("Line reeler");
  await begin(winder, "Wind the line on a wooden reel");
  const second = await begin(reeler, "Wind the line on the wooden reel");
  await open(page, "home");
  await page.getByRole("link", { name: /Two tickets that are worked on seem to ask for the same/ }).click();
  await one.getByRole("button", { name: "Only: Wind the line on a wooden reel" }).click();
  const sure = page.getByRole("alertdialog");
  if (await sure.isVisible()) await sure.getByRole("button").last().click();
  await expect(page.getByText("Two tickets that are worked on seem to ask for the same")).toHaveCount(0);
  expect((await boss.use("tickets_get", { ticket: second })).ticket.category).toBe("duplicate");
  await expect.poll(async () => JSON.stringify(await reeler.use("inbox_list", {}))).toContain(second);
  code.remove();
});
