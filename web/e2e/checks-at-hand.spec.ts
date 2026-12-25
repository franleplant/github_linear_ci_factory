import { expect, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

// What someone finds at first, without having asked to see everything.
test.use({ full: false });

const weights = `name = "Weights"
on = [{ event = "pull.tried" }, { event = "branch.moved", when = "event.data.branch == 'main'" }]

[[steps]]
id = "scales"
run = "grep -q brass weights.txt || { echo the weights; echo are not of brass; exit 1; }"
check = "scales"
`;

test("a check that failed is said although no rule asks for it, and becomes a rule in a few presses", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { name: "Balances", handle: "balances", visibility: "organization" });
  const code = await Code.create(owner, "balances", { "weights.txt": "lead\n" });
  await signIn(page);

  // A repository says that nothing tests it, and where that changes.
  await open(page, "code/balances");
  await expect(page.getByText("Nothing tests this repository yet.")).toBeVisible();
  await expect(page.getByRole("link", { name: "Set up checks" })).toHaveAttribute("href", new RegExp(`/workflows/all.*${code.id}`));

  const machine = await Machine.attach(owner, code);
  code.push("main", { ".forge/workflows/weights.toml": weights }, "Look at the weights");
  // Then it says how they went, on the first page and beside each commit.
  await machine.work();
  await expect(page.getByRole("main").getByRole("link", { name: "Failed" })).toBeVisible();
  await expect(page.getByText("Nothing tests this repository yet.")).toHaveCount(0);
  code.push("main", { "weights.txt": "brass\n" }, "Make them of brass");
  await machine.work();
  await expect(page.getByRole("main").getByRole("link", { name: "Passed" })).toBeVisible();
  await page.getByRole("link", { name: "Commits", exact: true }).click();
  const newest = page.getByRole("list", { name: "Commits" }).getByRole("listitem").first();
  await expect(newest).toContainText("Make them of brass");
  await newest.getByRole("link", { name: "Passed" }).click();
  await expect(page.getByRole("heading", { name: "Checks", level: 1 })).toBeVisible();
  await expect(page.getByText("No rule asks for scales")).toBeVisible();

  code.push("tin", { "weights.txt": "tin\n" }, "Make them of tin");
  const { pull } = (await asSam(request, "pulls_create", { unsure: {}, repo: code.id, branch: "tin", title: "Make the weights of tin", description: "Brass is dear." })).output;
  await machine.work();
  await open(page, `pulls/${pull.id}`);
  const main = page.getByRole("article");
  await expect(main.getByRole("heading", { name: "A check failed, and no rule asks for it" })).toBeVisible();
  await expect(main.getByText("are not of brass")).toBeVisible();
  // It is said on every part of the page, and again before anyone merges.
  await page.getByRole("link", { name: "Conversation", exact: true }).click();
  await expect(main.getByText("scales failed.").filter({ visible: true })).toBeVisible();
  await page.getByRole("button", { name: "Merge", exact: true }).click();
  const sure = page.getByRole("alertdialog").or(page.getByRole("dialog"));
  await expect(sure.getByText("The check scales failed.")).toBeVisible();
  await sure.getByRole("button", { name: "Keep things as they are" }).click();
  await expect(sure).toHaveCount(0);

  await page.getByRole("link", { name: "Evidence", exact: true }).click();
  await page.getByRole("link", { name: "Make it a rule that this passes" }).click();
  const form = page.getByRole("dialog", { name: "Add a rule" });
  await expect(form.getByRole("textbox", { name: "Checks that have to pass" })).toHaveValue("scales");
  await expect(form.getByLabel("Why", { exact: true })).toBeFocused();
  await page.keyboard.type("Tin wears off");
  // What a workflow gives is one press away, and what few rules need says how it is.
  const known = form.getByRole("button", { name: "scales", exact: true });
  await expect(known).toHaveAttribute("aria-pressed", "true");
  await known.click();
  await expect(form.getByRole("textbox", { name: "Checks that have to pass" })).toHaveValue("");
  await known.click();
  await expect(form.getByRole("checkbox", { name: "Use the merge queue" })).toBeHidden();
  await form.getByText("How changes go in").click();
  await form.getByRole("checkbox", { name: "No merge commits" }).check();
  await expect(form.locator("summary", { hasText: "How changes go in" })).toContainText("no merge commits");
  await form.getByRole("button", { name: "Save rule" }).click();
  await expect(form).toHaveCount(0);
  await expect(page.getByText("These checks have to pass on exactly what goes in: scales.")).toBeVisible();

  await open(page, `pulls/${pull.id}`);
  await expect(page.locator("#needed").getByText("1 check did not pass: scales.")).toBeVisible();
  await expect(page.getByRole("heading", { name: "A check failed, and no rule asks for it" })).toHaveCount(0);

  // A second check goes into the same rule.
  await open(page, "code/balances/rules?check=scales&check=polish");
  const change = page.getByRole("dialog", { name: "Change" });
  await expect(change.getByRole("textbox", { name: "Checks that have to pass" })).toHaveValue("scales\npolish");
  await expect(change.getByText("No workflow here has a step with the check polish.")).toBeVisible();
});
