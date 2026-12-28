// After something went wrong: which change did it, whose it was, what else that agent touched, what was
// built on it since, and taking it back (NAV-2, PR-16, EV-18, MCP-5).
import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, open, signIn } from "./product";

test.use({ video: "off", full: false });

const taste = `name = "Taste it"
on = [{ event = "branch.moved", when = "event.data.branch == 'main'" }]

[[steps]]
id = "sweetness"
run = "grep -q 'spoons = 2' syrup.ts || { echo two spoons were expected; exit 1; }"
check = "sweetness"
`;
const syrup = (spoons: number, more = "") => `export function syrup(): number {\n  const spoons = ${spoons};\n  return spoons;\n}\n${more}`;

test("whoever finds main broken sees which change did it, what was built on it, what else its agent did, and takes it back", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Syrup makers", handle: "syrup-makers", visibility: "organization" });
  const code = await Code.create(boss, "syrup", { "syrup.ts": syrup(2) });
  const stirrer = await Agent.at(request, "Hasty stirrer", `repo:${code.id}`);
  const pourer = await Agent.at(request, "Careful pourer", `repo:${code.id}`);
  const workflow = await boss.use("workflows_save", { place: `repo:${code.id}`, text: taste });
  await signIn(page);
  expect((await page.request.post("/api/v1/acme/workflows.turn_on", { data: { workflow: workflow.id } })).ok()).toBe(true);
  const machine = await Machine.attach(boss, code);

  const merge = async (who: Agent, branch: string, title: string, files: Record<string, string>): Promise<number> => {
    const by = { token: who.token, email: "agent@example.com" };
    const at = (await boss.use("code_branches", { repo: code.id })).items.find((b: { name: string }) => b.name === "main").commit;
    code.fetch();
    const head = code.push(branch, files, title, at, by);
    const { pull } = await who.use("pulls_create", { repo: code.id, branch, title, description: "As it was asked.", unsure: {} });
    await who.use("pulls_merge", { pull: pull.id, head });
    return pull.id;
  };
  const bad = await merge(stirrer, "nine-spoons", "Make the syrup much sweeter", { "syrup.ts": syrup(9) });
  expect(await machine.work()).toBe(false);
  await merge(pourer, "bottles", "Fill bottles with the syrup", { "bottle.ts": 'import { syrup } from "./syrup";\nexport const full = (): number => syrup() * 10;\n' });
  expect(await machine.work()).toBe(false);
  const bug = await boss.use("tickets_create", { team: "syrup-makers", type: "bug", title: "The syrup is far too sweet" });

  // Now says that main fails, and about which change. Whoever cannot manage the repository has nothing to do about it.
  await open(page, "home");
  const line = page.getByText("The checks of main in syrup fail (sweetness)").filter({ visible: true }).first();
  await expect(line).toBeVisible();
  const needs = JSON.stringify((await pourer.use("home_show", {})).needs);
  expect(needs).not.toContain("The checks of main");

  // Its page has the words of the check, and leads to its agent and all that this one did.
  await open(page, `pulls/${bad}`);
  const main = page.getByRole("article");
  await expect(main.getByRole("heading", { name: "The checks of main failed once this was in" })).toBeVisible();
  await expect(main.getByText("two spoons were expected")).toBeVisible();
  await open(page, `agents/a/${stirrer.id}`);
  const did = page.getByRole("list", { name: "What came of its work" });
  await expect(did.getByRole("link", { name: "Make the syrup much sweeter" })).toBeVisible();
  await expect(did).toContainText("Merged");
  await page.getByRole("link", { name: "Everything it did" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "What Hasty stirrer did" })).toBeVisible();
  const all = page.getByRole("list", { name: "Activity" });
  await expect(all).toContainText("Make the syrup much sweeter");
  await expect(all).not.toContainText("Fill bottles");

  // Taking it back says first what was built on it, and can settle the ticket that complained.
  await open(page, `pulls/${bad}`);
  await page.getByRole("button", { name: "Revert", exact: true }).click();
  const form = page.getByRole("dialog", { name: "Revert" });
  await expect(form.getByText("One later change was built on it, and stays:")).toBeVisible();
  await expect(form.getByRole("link", { name: "Fill bottles with the syrup" })).toBeVisible();
  await form.getByRole("textbox", { name: "Why it has to go" }).fill("Nobody can drink it.");
  await form.getByRole("combobox", { name: "Tickets this settles" }).fill("far too sweet");
  await page.getByRole("option", { name: "The syrup is far too sweet" }).click();
  await form.getByRole("button", { name: "Revert", exact: true }).click();
  await expect(page.getByRole("heading", { level: 1, name: "Revert: Make the syrup much sweeter" })).toBeVisible();
  await expect(main.getByText("This takes an earlier change back, line for line")).toBeVisible();
  await expect(main.getByRole("heading", { name: "Look at these as well" })).toBeVisible();
  const back = page.url();

  // It is not back before that merged.
  await open(page, `pulls/${bad}`);
  await expect(main.getByText("This is about to be taken back")).toBeVisible();
  await page.goto(back);
  await page.getByRole("button", { name: "Merge", exact: true }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Merge", exact: true }).click();
  await expect(page.getByRole("article").getByText("merged it into")).toBeVisible();
  expect(await machine.work()).toBe(true);
  await open(page, `pulls/${bad}`);
  await expect(main.getByText("This was taken back")).toBeVisible();
  expect((await boss.use("tickets_get", { ticket: bug.id })).ticket.category).toBe("done");
  await open(page, "home");
  await expect(page.getByRole("heading", { level: 1, name: "Inbox" })).toBeVisible();
  await expect(page.getByText("The checks of main in syrup fail")).toHaveCount(0);
});
