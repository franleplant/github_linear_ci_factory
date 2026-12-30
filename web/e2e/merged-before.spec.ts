import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("a fault in one merged change is found in the others that have it, and all are repaired in one step", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "candy-shop", name: "Candy shop" });
  const code = await Code.create(owner, "candy", { "README.md": "Prices for sweets\n" });
  const place = `repo:${code.id}`;
  const pia = await member(browser, "Pia Sugar");
  for (const at of ["team:candy-shop", place]) await owner.use("access_give", { place: at, to: { member: pia.id }, level: "manage" });
  const joins = async (name: string) => {
    const agent = await Agent.at(request, name, place);
    await owner.use("access_give", { place: "team:candy-shop", to: { member: agent.id }, level: "write" });
    await owner.use("access_add_to_team", { team: "candy-shop", member: agent.id });
    return agent;
  };
  const [toffee, nougat] = [await joins("Toffee pricer"), await joins("Nougat pricer")];
  const merges = async (who: Agent, title: string, description: string, path: string, text: string, closes: string[] = []) => {
    const from = (await who.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
    const branch = path.replace(/\W/g, "-");
    await who.use("code_edit", { repo: code.id, from, new_branch: branch, message: title, changes: [{ do: "add", path, text }] });
    const { pull } = await who.use("pulls_create", { repo: code.id, branch, title, description, unsure: {}, closes });
    await owner.use("pulls_merge", { pull: pull.id, head: pull.head });
    return pull.id as number;
  };
  const ticket = (await owner.use("tickets_create", { team: "candy-shop", title: "Price each toffee", unrelated: true })).id as string;
  await toffee.use("tickets_claim", { ticket });
  const first = await merges(toffee, "Price each toffee", "As the ticket asks.", "toffee.ts", "export const toffee = (cents: number) => Math.floor(cents) / 100;\n", [ticket]);
  await merges(nougat, "Price nougat by weight", "By the gram.", "nougat.ts", "export const nougat = (grams: number) => Math.floor(grams * 3);\n");
  await merges(nougat, "Add a tip", "Ten percent.", "tip.ts", "export const tip = (price: number) => Math.round(price / 10);\n");
  await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.category).toBe("done");

  await page.context().addCookies(pia.cookies);
  await open(page, `at/pull:${first}`);
  await say(page, "This change of an agent merged a while ago. Pia finds that it rounds prices down.");
  await page.getByRole("button", { name: "Details" }).click();
  await page.getByRole("button", { name: "Correct for good" }).click();
  const form = page.getByRole("dialog");
  await form.getByRole("textbox").fill("Never round a price down with Math.floor. Use Math.round.");
  await form.getByRole("button", { name: "Choose where to keep it" }).click();
  await page.getByRole("radio", { name: /All agents of .*Candy shop/ }).check();
  await page.getByRole("button", { name: "Keep exactly this" }).click();

  const earlier = page.getByRole("group", { name: "Which are wrong?" });
  await expect(earlier.getByRole("checkbox")).toHaveCount(2);
  await expect(earlier.getByText("Math.floor(grams * 3)")).toBeVisible();
  await expect(earlier).not.toContainText("Add a tip");
  await say(page, "Another change has the same fault. Its agent wrote nothing about it, but the line shows it.");
  await look(page);
  for (const name of ["Price each toffee", "Price nougat by weight"]) await earlier.getByRole("checkbox", { name }).check();
  await page.getByRole("button", { name: "Have 2 done again" }).click();
  await expect(earlier).toHaveCount(0);
  await expect(page.locator("summary", { hasText: "Done again" })).toContainText("0 of 2");
  await say(page, "One step, and each goes back to the agent that made it.");
  await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.reopened_why).toContain("Never round a price down");
  const all = await page.request.post(`/api/v1/${org}/tickets.list`, { data: { team: "candy-shop" } });
  const made = (await all.json()).output.items.find((t: { title: string }) => /^Put pull request \d+ right$/.test(t.title));
  expect(made?.assignee).toBe(nougat.id);
  await open(page, `tickets/t/${made.id}`);
  await expect(page.getByRole("link", { name: /Price nougat by weight/ }).first()).toBeVisible();
  await look(page);
});
