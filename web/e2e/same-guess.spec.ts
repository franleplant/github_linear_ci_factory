// A customer pays too little because an agent had guessed something. Nothing is deployed or released from here. The
// ticket still names the change with the guess, and once that is taken back, the other change on the same guess.
import { expect, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("a fault leads to the guess behind it, and to what else rests on that guess", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "hazel-yard", name: "Hazel yard", visibility: "organization" });
  const nora = await member(browser, "Nora Hazel");
  await boss.use("access_give", { place: "team:hazel-yard", to: { member: nora.id }, level: "manage" });
  const code = await Code.create(boss, "hazel-till", { "till.md": "Till\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: nora.id }, level: "write" });
  const agent = await Agent.join(request, "Hazel one", "hazel-yard");
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: agent.id }, level: "write" });
  const land = async (branch: string, title: string, assumed: string[]) => {
    code.fetch();
    const head = code.push(branch, { [`${branch}.ts`]: "1\n" }, title, "origin/main", { token: agent.token, email: "hazel@example.com" });
    const ticket = (await boss.use("tickets_create", { team: "hazel-yard", title: `${title}, please`, unrelated: true })).id as string;
    const { pull } = await agent.use("pulls_create", { repo: code.id, branch, title, description: "As asked.", closes: [ticket], unsure: { assumed } });
    await boss.use("pulls_merge", { pull: pull.id, head });
    return pull.id as number;
  };
  const guess = "Nuts are sold by the whole kilo.";
  const sum = await land("sum", "Add up the basket", [guess]);
  await land("bags", "Choose the size of the bag", [guess]);
  await land("hours", "Show when the yard is open", []);

  const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
  await context.addCookies(nora.cookies);
  const page = await context.newPage();
  const made = await page.request.post("/api/v1/acme/tickets.create", { data: { team: "hazel-yard", title: "The basket is short by half a kilo", type: "bug", unrelated: true } });
  const bug = (await made.json()).output.id as string;
  await open(page, `tickets/t/${bug}`);
  const may = page.locator("section").filter({ has: page.getByRole("heading", { name: "What may have brought it" }) }).last();
  const first = may.getByRole("listitem").first();
  await expect(first).toContainText("Add up the basket");
  await expect(first).toContainText(`It assumed: ${guess}`);
  await expect(first).toContainText(/let it in/);
  await expect(may.getByText("2 other changes merged in the two weeks before")).toBeVisible();
  // So far nothing speaks against the other one.
  await expect(page.getByText("on the same guess")).toHaveCount(0);

  await first.getByRole("button", { name: "Revert" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Revert" }).click();
  await expect(page.getByRole("heading", { name: "Revert: Add up the basket" })).toBeVisible();
  const look = page.locator("section").filter({ has: page.getByRole("heading", { name: "Look at these as well" }) }).last();
  await expect(look).toContainText("This rests on the same guess and may be wrong too:");
  await expect(look.getByRole("link", { name: "Choose the size of the bag" })).toBeVisible();

  // The ticket says the same, and is where it is made sure that it does not happen again.
  await open(page, `tickets/t/${bug}`);
  await expect(page.getByRole("heading", { name: "What brought it" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Being taken back" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Choose the size of the bag" })).toBeVisible();
  await page.getByRole("button", { name: "Correct for good" }).click();
  await page.getByRole("textbox", { name: "What should the agent do from now on?" }).fill("Ask before you round a weight.");
  await page.getByRole("button", { name: "Choose where to keep it" }).click();
  await expect(page).toHaveURL(/agents\/correction\//);
  await open(page, `pulls/${sum}`);
  await expect(page.getByText("Said to have brought")).toBeVisible();
  await context.close();
});
