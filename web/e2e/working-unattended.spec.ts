import { expect, look, say, test } from "./film";
import { Code } from "./machine";
import { Keys, mail, signUp } from "./person";
import { Agent, open, org } from "./product";

test("a person tries a policy on what merged before, turns it on, and only what it covers merges by itself", { tag: "@film" }, async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "handbook", name: "Handbook" });
  const code = await Code.create(owner, "site-handbook", { "README.md": "How we work.\n", "site.sh": "echo Hello\n" });
  const propose = async (branch: string, title: string, files: Record<string, string>) => {
    const head = code.push(branch, files, title);
    const made = await owner.use("pulls_create", { unsure: {}, repo: code.id, branch, title, description: `${title}.` });
    return { id: made.pull.id as number, head };
  };
  const state = async (id: number) => (await owner.use("pulls_get", { pull: id })).pull;
  // What people merged so far.
  for (const [branch, title, files] of [
    ["holidays", "Say how to book a holiday", { "docs/holidays.md": "Tell your team first.\n" }],
    ["greeting", "Greet by name", { "site.sh": "echo Hello, $1\n" }],
    ["rooms", "List the meeting rooms", { "docs/rooms.md": "North and South.\n" }],
  ] as const) {
    const p = await propose(branch, title, files);
    await owner.use("pulls_merge", { pull: p.id, head: p.head });
  }

  await Keys.on(page);
  await owner.use("access_invite", { email: "noor.handbook@example.com", role: "admin", place: "team:handbook", level: "manage" });
  await page.goto(/http\S+\/join\/\S+/.exec((await mail("noor.handbook@example.com", /invited you/)).body)?.[0] ?? "");
  await say(page, "Noor looks after the handbook. She joins with an account of her own.");
  await signUp(page, "Noor", "noor.handbook@example.com");
  await page.getByRole("button", { name: `Join ${org}` }).click();
  await expect(page.getByRole("navigation", { name: "Main screens" }).first()).toBeVisible();
  await open(page, "code/site-handbook/rules");
  await say(page, "Nothing merges by itself to begin with. Noor wants small changes to the handbook to.");
  const part = page.getByRole("region", { name: "Merging without a person" });
  await part.getByRole("button", { name: "Add a policy" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("Only in").fill("docs/**");
  await say(page, "Only documentation, only in one folder, and only up to a size.");
  await form.getByLabel("Why").fill("Small fixes to the handbook waited for days, and none needed a change");
  await form.getByRole("button", { name: "Try it" }).click();

  await expect(part.getByText("Only reports")).toBeVisible();
  await expect(part.getByText("Of the last 3 pull requests that merged, 2 would have merged by themselves.")).toBeVisible();
  await say(page, "It changes nothing yet. It says what it would have done with what merged before.");
  await part.getByText("Each of them").click();
  await expect(part.getByText(/It touches files that the policy leaves out/)).toBeVisible();
  await look(page);
  await expect(part.getByText(/without anyone having looked at it/)).toBeVisible();
  await page.screenshot({ path: "../evidence-out/unattended-tried.png", fullPage: true });
  await say(page, "And it says plainly what turning it on means.");
  const early = await propose("lunch", "Say when lunch is", { "docs/lunch.md": "At one.\n" });
  expect((await state(early.id)).state).toBe("open");
  await part.getByRole("button", { name: "Turn on" }).click();
  await form.getByLabel("Why").fill("It would have let in only what we would have accepted");
  await look(page);
  await form.getByRole("button", { name: "Turn on" }).click();
  await expect(part.getByText("On", { exact: true })).toBeVisible();

  await expect(async () => expect((await state(early.id)).state).toBe("merged")).toPass();
  const { landed } = await state(early.id);
  expect(landed.automatic).toBe(true);
  expect(JSON.stringify(landed.met)).toContain("unattended");
  const other = await propose("shout", "Greet louder", { "site.sh": "echo HELLO\n" });
  await expect(part.getByText("Of the last 4 pull requests that merged, 3 would have merged by themselves.")).toBeVisible();
  await say(page, "What waited and is covered has merged. A change to code still waits for a person.");
  expect((await state(other.id)).state).toBe("open");
  await look(page);
  await part.getByRole("button", { name: "Only report" }).click();
  await form.getByLabel("Why").fill("Only a trial for now");
  await form.getByRole("button", { name: "Only report" }).click();
  await expect(part.getByText("Only reports")).toBeVisible();
});
