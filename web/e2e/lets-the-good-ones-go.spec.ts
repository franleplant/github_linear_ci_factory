// Changes of someone's agents wait for them, whether or not anybody asked. Those that rest on a guess are put aside
// with the reason, and the others are approved or merged in one go.
import { expect, test } from "./film";
import { Code } from "./machine";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";

test.use({ video: "off", full: false });

test("whoever answers for agents lets their good changes go together, and a guess is not among them", async ({ browser, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "medlar-yard", name: "Medlar yard" });
  const noor = await member(browser, "Noor Medlar");
  await boss.use("access_give", { place: "team:medlar-yard", to: { member: noor.id }, level: "manage" });
  const code = await Code.create(boss, "medlar-pages", { "README.md": "Medlars.\n" });
  await boss.use("access_give", { place: `repo:${code.id}`, to: { member: noor.id }, level: "manage" });
  const ticket = (await boss.use("tickets_create", { team: "medlar-yard", title: "Write the medlar pages", unrelated: true })).id as string;
  const pages = ["Explain medlar jam", "Explain medlar trees", "Explain medlar prices"];
  const branch = (i: number) => `medlar-${i}`;
  for (const [i, title] of pages.entries()) code.push(branch(i), { [`docs/${i}.md`]: `${title}.\n` }, title);
  const mind = new Mind((turn): Line => {
    const title = pages[turn];
    if (title) return { uses: [["use", { operation: "pulls.create", input: { repo: code.id, branch: branch(turn), title, description: "As asked.", unsure: turn === 2 ? { assumed: ["Prices are per kilo."] } : {} } }]] };
    return { uses: [["finish", { outcome: "done", summary: "The pages are there.", not_done: [] }]] };
  });
  let provider: { id: string } | undefined;
  try {
    provider = await boss.use("providers_connect", { kind: "compatible", name: "Medlar models", key: "the-model-key", address: await mind.start(), models: [{ name: "medlar-large", context: 100_000, output: 4000, costs: { input: 3, output: 15 } }] });
    const context = await browser.newContext({ viewport: { width: 1280, height: 1000 } });
    await context.addCookies(noor.cookies);
    const page = await context.newPage();
    const api = async (op: string, data: object) => {
      const r = await page.request.post(`/api/v1/acme/${op}`, { data });
      expect(r.ok(), await r.text()).toBe(true);
      return (await r.json()).output;
    };
    // One asks for a look, as agents elsewhere do.
    const elsewhere = await Agent.at(request, "Medlar helper", `repo:${code.id}`);
    code.push("medlar-hours", { "docs/hours.md": "Open at nine.\n" }, "Hours", "origin/main", { token: elsewhere.token, email: "medlar@example.com" });
    const { pull: hours } = await elsewhere.use("pulls_create", { repo: code.id, branch: "medlar-hours", title: "Say when medlars are sold", description: "Asked for.", unsure: {} });
    await elsewhere.use("pulls_ask_review", { pull: hours.id, who: [{ member: noor.id }] });
    const agent = (await api("agents.save", { text: `name = "Medlar writer"\nabout = "Writes."\nmodel = "medlar-large"\ninstructions = "Help."\ntools = ["tickets.*", "pulls.*"]\nmay = { write = ["team:medlar-yard", "repo:${code.id}"] }` })).agent.id;
    await api("tickets.give", { ticket, agent });
    const waiting = async () => (await api("pulls.list", { waiting: true })).items as { pull: { id: number; title: string }; merges?: string; doubtful?: string }[];
    await expect.poll(async () => (await waiting()).map((x) => [x.pull.title, x.merges, x.doubtful]).sort(), { timeout: 30_000 }).toEqual([
      ["Explain medlar jam", "at_once", undefined],
      ["Explain medlar prices", "at_once", "guessed"],
      ["Explain medlar trees", "at_once", undefined],
      ["Say when medlars are sold", undefined, undefined],
    ]);

    await open(page, "pulls/review");
    const groups = page.locator("section.grouped");
    await expect(groups.locator("h2")).toHaveText(["Look closely", "Small and routine"]);
    await expect(groups.nth(0).locator(".name")).toHaveText(["Explain medlar prices"]);
    await expect(groups.nth(0)).toContainText("It rests on a guess");

    await page.getByRole("link", { name: "Review together" }).click();
    const bar = page.getByRole("region", { name: "All of these" });
    for (let i = 0; i < 3; i++) await page.keyboard.press("j");
    await expect(bar).toContainText("3 of 3 seen");
    await bar.getByRole("button", { name: "Approve 1 and merge 2" }).click();
    const asked = page.getByRole("alertdialog", { name: "Let 3 pull requests go?" });
    await expect(asked.getByRole("listitem")).toHaveCount(3);
    await expect(asked).not.toContainText("Explain medlar prices");
    await asked.getByRole("button", { name: "Approve 1 and merge 2" }).click();
    await expect(page.getByText("You approved 1. You let 2 merge.")).toBeVisible();
    const states = (await boss.use("pulls_list", { repo: code.id, finished: true })).items.map((x: { pull: { title: string } }) => x.pull.title).sort();
    expect(states).toEqual(["Explain medlar jam", "Explain medlar trees"]);

    // What is left is the one that rests on a guess. Merging it there leads to nothing more.
    await page.getByRole("link", { name: "Next review" }).click();
    await expect(page.getByRole("heading", { name: "Explain medlar prices", level: 1 })).toBeVisible();
    await expect(page.getByText("Prices are per kilo.")).toBeVisible();
    expect((await waiting()).map((x) => x.pull.title)).toEqual(["Explain medlar prices"]);
  } finally {
    if (provider) await boss.use("providers_disconnect", { provider: provider.id });
    await mind.stop();
  }
});
