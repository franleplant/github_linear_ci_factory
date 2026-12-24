import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Agent, open, signIn } from "./product";

test.beforeAll(async ({ request }) => {
  // After a failure this starts again, and the team is there already.
  await Agent.owner(request).use("access_create_team", { name: "Lighthouse", handle: "light", visibility: "organization" }).catch(() => undefined);
});

test("a ticket shows who asked for it and what came of it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const agent = await Agent.join(request, "Keeper", "light");
  const code = await Code.create(boss, "lamp", { "lamp.sh": "echo dark\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: (await agent.use("access_me", {})).id }, level: "write" });
  const epic = (await boss.use("tickets_create", { team: "light", title: "Ships must see the coast at night" })).id;
  const lamp = (await boss.use("tickets_create", { team: "light", title: "Light the lamp" })).id;
  await boss.use("tickets_link", { ticket: lamp, kind: "child_of", other: epic });

  await signIn(page);
  await open(page, `tickets/t/${lamp}`);
  const trace = page.getByRole("list", { name: "From who asked for it to where it is now" });
  await expect(trace).toContainText("Ships must see the coast at night");
  await expect(trace).toContainText("Asked for");
  // It is at the end of the side, and the film has to show it.
  await trace.getByRole("listitem").last().scrollIntoViewIfNeeded();
  await say(page, "At the side of every ticket is its trace. This one is part of something larger, which Sam asked for.");

  await say(page, "Keeper, an agent, proposes a change that closes it.");
  const head = code.push("light", { "lamp.sh": "echo bright\n" }, "Light the lamp");
  const { pull } = await agent.use("pulls_create", { unsure: {}, repo: code.id, branch: "light", title: "Turn the lamp on", description: "It was dark.", closes: [lamp] });
  await expect(trace).toContainText("Turn the lamp on");
  await expect(trace).toContainText("Keeper");
  await trace.getByRole("listitem").last().scrollIntoViewIfNeeded();
  await say(page, "The pull request appears below the ticket by itself.");

  await boss.use("pulls_merge", { pull: pull.id, head });
  await expect(trace.getByRole("listitem").filter({ hasText: /^Merge/ })).toContainText("main");
  await trace.getByRole("listitem").last().scrollIntoViewIfNeeded();
  await say(page, "Once it merged, the ticket is done, and the trace says who merged it, where, and when.");
  await page.screenshot({ path: "../evidence-out/trace.png" });

  await trace.getByRole("link", { name: "Ships must see the coast at night" }).first().click();
  await expect(page.getByRole("heading", { name: "Ships must see the coast at night" })).toBeVisible();
  await expect(trace).toContainText("Turn the lamp on");
  await trace.getByRole("listitem").last().scrollIntoViewIfNeeded();
  await say(page, "From the larger ticket, the trace leads on to everything that came of it.");
  await look(page);
});
