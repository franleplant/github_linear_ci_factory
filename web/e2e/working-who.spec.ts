import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test("one page says what every agent works on, for which goal, and which of them waits for a person", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const me = (await boss.use("access_me", {})).id;
  await boss.use("access_create_team", { name: "Bridge", handle: "bridge", visibility: "organization" });
  const { id: goal } = await boss.use("projects_create", { name: "Cross the river dry", teams: ["bridge"], goal: "Nobody has to wade." });
  const [plank, rivet, idler] = [await Agent.join(request, "Plank", "bridge"), await Agent.join(request, "Rivet", "bridge"), await Agent.join(request, "Loiter", "bridge")];
  const add = async (title: string) => (await boss.use("tickets_create", { team: "bridge", title, project: goal })).id as string;
  const [saw, paint] = [await add("Saw the planks"), await add("Paint the railing")];
  await plank.use("tickets_claim", { ticket: saw });
  await rivet.use("tickets_claim", { ticket: paint });
  await rivet.use("decisions_ask", {
    conversation: `ticket:${paint}`,
    question: "Which color should the railing have?",
    options: [{ label: "Red", consequence: "It is seen in fog" }, { label: "Green", consequence: "It goes with the trees" }],
    recommended: 0,
    ask: [me],
    about: [`ticket:${paint}`],
  });

  await signIn(page, "agents");
  const part = (name: string) => page.locator(".who-works > section").filter({ has: page.getByRole("heading", { name }) });
  const row = (name: string) => page.locator(".who-works").getByRole("listitem").filter({ hasText: name });
  // Other scripts leave work behind, and then goals start closed.
  const river = page.locator(".who-works-goal").filter({ hasText: "Cross the river dry" });
  const show = async () => {
    await expect(river).toBeVisible();
    if ((await river.getAttribute("open")) === null) await river.locator("summary").click({ position: { x: 2, y: 10 } });
  };
  await show();
  await expect(row("Plank")).toContainText("Saw the planks");
  await expect(row("Plank")).toContainText("It is working on this ticket.");
  await expect(row("Rivet")).toContainText("Asked a question and waits for the answer");
  await expect(row("Rivet")).toContainText("Sam");
  await expect(part("Cannot go on").getByRole("listitem").filter({ hasText: "Rivet" })).toContainText("Cross the river dry");
  await expect(river).not.toContainText("Rivet");
  await say(page, "These agents run in programs elsewhere. Plumbline shows all the same what each works on, and for which goal.");
  await say(page, "Rivet cannot go on, so it comes first. It waits for Sam.");
  await page.screenshot({ path: "../evidence-out/who-works-on-what.png", fullPage: true });
  await row("Rivet").getByRole("link", { name: "Paint the railing" }).click();
  await expect(page.getByText("Which color should the railing have?").first()).toBeVisible();
  await look(page);

  await open(page, "home");
  await page.getByRole("list", { name: "Agents wait for you" }).getByRole("link", { name: "Which color should the railing have?" }).click();
  const asked = page.getByRole("article");
  await expect(asked.getByRole("link", { name: "Paint the railing" })).toBeVisible();
  await expect(asked.getByRole("link", { name: "Cross the river dry" })).toBeVisible();
  await say(page, "The question says which ticket and which goal it is for.");
  await asked.getByRole("button", { name: "Answer" }).click();
  await open(page, "agents");
  await show();
  await expect(row("Rivet")).toContainText("It is working on this ticket.");
  await say(page, "Sam answers, and Rivet goes on.");

  await open(page, "agents/all");
  const those = (state: string) => page.getByRole("list", { name: state }).getByRole("listitem");
  await expect(those("At work").filter({ hasText: "Rivet" })).toBeVisible();
  await expect(those("Nothing on record").filter({ hasText: "Loiter" })).toBeVisible();
  await open(page, `agents/a/${idler.id}`);
  await expect(page.getByText("Nothing that you can see is on record.")).toBeVisible();
  await open(page, `agents/a/${plank.id}`);
  await expect(page.getByRole("list", { name: "What it is doing now" })).toContainText("Saw the planks");

  // Nothing is missing by the rules, and nothing shows that it works. That is not good news.
  const code = await Code.create(boss, "bridge", { "plan.txt": "none\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: plank.id }, level: "write" });
  code.push("planks", { "plan.txt": "planks\n" }, "Saw the planks");
  const { pull } = await plank.use("pulls_create", { repo: code.id, branch: "planks", title: "Saw the planks to length", description: "They fit.", closes: [saw], unsure: {} });
  await open(page, "pulls?repo=bridge");
  await expect(page.getByRole("listitem").filter({ hasText: "Saw the planks to length" })).toContainText("Claims nothing");
  await open(page, `pulls/${pull.id}`);
  await expect(page.getByText("No rule holds it back.").first()).toBeVisible();
  await expect(page.locator('.status[data-tone="good"]').filter({ hasText: "Nothing is missing" })).toHaveCount(0);
  await say(page, "Plank proposes a change. The rules would let it merge, but it claims nothing, so it is not shown as a success.");
  await page.screenshot({ path: "../evidence-out/no-rule-holds-it-back.png", fullPage: true });
});
