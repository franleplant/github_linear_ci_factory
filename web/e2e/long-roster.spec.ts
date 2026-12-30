// The list of all agents is quick with hundreds of them: it does not ask again for what it was told (FAC-36, QUAL-3).
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test("the list of all agents says what each one does without asking for every piece of work", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Ropewalk", handle: "ropewalk" });
  const titles = ["Twist the hemp for the long rope", "Tar the rope before the winter"];
  const ids: string[] = [];
  for (const [i, title] of titles.entries()) {
    const agent = await Agent.join(request, `Ropemaker ${i + 1}`, "ropewalk");
    const { id } = await sam.use("tickets_create", { team: "ropewalk", title, unrelated: true });
    await agent.use("tickets_claim", { ticket: id });
    ids.push(id);
  }
  await signIn(page);
  const asked: string[] = [];
  page.on("request", (r) => {
    if (/\/(tickets|pulls)\.get$/.test(r.url())) asked.push(r.postData() ?? "");
  });
  await open(page, "agents/all?by=none");
  for (const title of titles) await expect(page.locator(".roster-work").getByRole("link", { name: title })).toBeAttached();
  await expect(page.locator('#main [data-state="loading"]')).toHaveCount(0);
  expect(asked.filter((a) => ids.some((id) => a.includes(id)))).toEqual([]);
});
