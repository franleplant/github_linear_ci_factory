import { expect, say, test } from "./film";
import { Code } from "./machine";
import { member } from "./person";
import { Agent, asSam, open } from "./product";

test.use({ video: "off", full: false });

test("a person says once which of two changes stands, sees which agent heard it, and hears only of what goes against it", async ({ browser, request }) => {
  test.setTimeout(90_000);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "ferry-house", name: "Ferry house" });
  const code = await Code.create(boss, "ferry-times", { "times.toml": "last = 21\nfirst = 6\n" });
  const place = `repo:${code.id}`;
  const nora = await member(browser, "Nora Quay");
  for (const to of [place, "team:ferry-house"]) await asSam(request, "access_give", { place: to, to: { member: nora.id }, level: "manage" });
  const joins = async (name: string) => {
    const a = await Agent.at(request, name, place);
    await asSam(request, "access_add_to_team", { team: "ferry-house", member: a.id });
    await asSam(request, "access_set_sponsor", { agent: a.id, sponsor: { member: nora.id } });
    return a;
  };
  const [tide, rope] = [await joins("Tide reader"), await joins("Rope keeper")];
  let n = 0;
  const proposes = async (by: Agent, title: string, path: string, text: string, more: object = {}): Promise<{ id: number; head: string }> => {
    const branch = `ferry-${++n}`;
    const tips = (await by.use("code_branches", { repo: code.id })).items as { name: string; commit: string }[];
    const from = tips.find((t) => t.name === "main")?.commit;
    await by.use("code_edit", { repo: code.id, from, new_branch: branch, message: title, changes: [{ do: path === "times.toml" ? "write" : "add", path, text }] });
    return (await by.use("pulls_create", { repo: code.id, branch, title, description: `${title}.`, unsure: {}, ...more })).pull;
  };
  const sets = async (by: Agent, hour: number, title: string) => {
    const pull = await proposes(by, title, "times.toml", `last = ${hour}\nfirst = 6\n`);
    await boss.use("pulls_merge", { pull: pull.id, head: pull.head });
  };
  await sets(tide, 22, "The last ferry goes at ten");
  await sets(rope, 21, "The last ferry goes at nine");
  await sets(tide, 22, "The last ferry goes at ten after all");

  const context = await browser.newContext();
  await context.addCookies(nora.cookies);
  const page = await context.newPage();
  const now = page.getByRole("link", { name: "Agents undo each other's changes in times.toml" });
  await open(page, "home");
  await now.click();
  await page.getByRole("button", { name: "Tell them what to do" }).click();
  const form = page.getByRole("dialog");
  // Both sides, as the file reads with each of them.
  await expect(form.getByRole("group", { name: "Which of the two stands?" }).locator("label")).toContainText(["last = 22", "last = 21"]);
  await expect(form.getByLabel("What they are told")).toHaveValue("");
  await form.getByRole("radio", { name: /at nine/ }).check();
  await expect(form.getByLabel("What they are told")).toHaveValue(/^“The last ferry goes at nine” \(pull:\d+\) by Rope keeper stands\. Rope keeper, put that back in times\.toml\./);
  await form.getByRole("button", { name: "Send" }).click();
  await page.getByRole("link", { name: "See who heard it" }).click();
  await expect(page.getByRole("heading", { name: "What holds since" })).toBeVisible();
  const heard = (name: string) => page.getByRole("listitem").filter({ hasText: name }).filter({ hasText: /eard it/ });
  await expect(heard("Tide reader")).toContainText("Has not heard it yet");
  const settled = page.url();
  await say(page, "Nora chose one with two presses. Nobody has heard it yet.");

  // Whatever an agent does next brings it, once.
  const said = (await tide.use("home_show", {}))._from_a_person;
  expect(said.settled[0].say).toContain("by Rope keeper stands");
  expect((await tide.use("home_show", {}))._from_a_person).toBeUndefined();
  await expect(heard("Tide reader")).toContainText("Heard it");
  await expect(heard("Rope keeper")).toContainText("Has not heard it yet");

  // Doing it is no trouble, and taking it back is at once.
  await sets(rope, 21, "The last ferry goes at nine, as Nora said");
  await expect(heard("Rope keeper")).toContainText("Heard it");
  await sets(tide, 22, "The last ferry goes at ten once more");
  await expect(page.getByText("It went on after that.")).toBeVisible({ timeout: 30_000 });
  await page.getByRole("link", { name: "See what happened" }).click();
  await expect(page.getByText("They were told before, and it goes on")).toBeVisible();
  await expect(page.getByRole("button", { name: "Pause Tide reader" })).toBeVisible();
  expect(page.url()).not.toBe(settled);

  // Two changes for one ticket: one goes on, and the other is closed with the same press.
  const ticket = await boss.use("tickets_create", { team: "ferry-house", title: "Paint the ferry sign", unrelated: true });
  const blue = await proposes(tide, "Paint it blue", "blue.md", "Blue\n", { closes: [ticket.id] });
  const green = await proposes(rope, "Paint it green", "green.md", "Green\n", { closes: [ticket.id] });
  await open(page, "agents/flags");
  await page.getByRole("link", { name: "Agents do the same work twice" }).filter({ visible: true }).first().click();
  await page.getByRole("button", { name: "Tell them what to do" }).click();
  await form.getByRole("radio", { name: /Paint it green/ }).check();
  await form.getByRole("button", { name: "Send" }).click();
  await expect(form).toBeHidden();
  const state = async (id: number) => (await boss.use("pulls_get", { pull: id })).pull.state;
  await expect.poll(() => state(blue.id)).toBe("closed");
  expect(await state(green.id)).not.toBe("closed");

  await open(page, "agents/flags/decided");
  const list = page.getByRole("list", { name: "In each other's way, settled" });
  await expect(list.getByRole("listitem").filter({ hasText: "same work twice" })).toContainText("0 of 2 heard it");
  await expect(list.getByRole("listitem").filter({ hasText: "undo each other" })).toContainText("It went on");
  await context.close();
});
