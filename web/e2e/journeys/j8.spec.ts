import type { Locator } from "@playwright/test";
import { expect, look, say, test } from "../film";
import { member } from "../person";
import { Agent, goTo, open, org, signIn } from "../product";
import { Elsewhere, KEY, REPO, slackExport } from "./elsewhere";
import { Runner, eventually } from "./workshop";

test("J8: a team moves in", { tag: "@film" }, async ({ page, request, browser }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { handle: "harbour", name: "Harbour" });
  for (const m of [await member(browser, "Ada Lund", "ada@harbour.example"), await member(browser, "Bram", "bram@harbour.example")]) await boss.use("access_give", { place: "team:harbour", to: { member: m.id }, level: "write" });
  const there = new Elsewhere();
  const address = await there.start();
  const runner = await Runner.start(boss, "org");
  const missed = async (id: string) => (await boss.use("imports_missed", { import: id })).items as { key: string; part?: string; why: string; instead?: string }[];
  const done = () => expect(page.getByText("Imported", { exact: true }).first()).toBeVisible({ timeout: 60_000 });
  const ready = () => expect(page.getByText("Ready to look at").first()).toBeVisible({ timeout: 60_000 });
  /** Puts something where neither the caption nor the edge of the screen covers it. */
  const show = async (what: Locator) => {
    await expect(what).toBeVisible();
    await what.evaluate((e) => e.scrollIntoView({ block: "center", behavior: "instant" }));
  };
  const closer = () => show(page.getByRole("navigation", { name: "Look closer" }));
  try {
    await signIn(page);
    await say(page, "The harbour shop works on its company's own GitHub, and talks in Slack. Today it moves here.");
    await goTo(page, "Imports");
    await page.getByRole("button", { name: "New import" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("From").selectOption({ label: "GitHub" });
    await form.locator("summary", { hasText: "Name and address" }).click();
    await form.getByRole("textbox", { name: /^Address/ }).fill(address);
    await form.getByLabel("Key", { exact: true }).fill(KEY);
    await form.getByLabel("Repositories").fill(REPO);
    await form.getByLabel("Into the team").selectOption({ label: "Harbour" });
    await form.getByRole("textbox", { name: /^Name/ }).fill("Harbour's GitHub");
    await form.getByRole("button", { name: "Read import" }).click();

    await ready();
    const github = page.url().split("/imports/")[1]?.split("/")[0] ?? "";
    await say(page, "Plumbline has only read so far. It found the code, issues, pull requests, reviews and a release.");
    await look(page);
    await page.getByRole("link", { name: /^Not imported/ }).click();
    await closer();
    await say(page, "And it says what cannot come along, why, and what to do instead. Better to know that before than after.");
    await look(page);

    await page.getByRole("link", { name: "People", exact: true }).click();
    await closer();
    await say(page, "Ada was found by her address. GitHub does not say Bram's, so Sam says who that is. Noor is a customer, and gets no access.");
    await page.getByRole("listitem").filter({ hasText: "Bram" }).getByRole("button", { name: "Match" }).click();
    await form.getByLabel("Who is Bram here?").selectOption({ label: "Bram" });
    await form.getByRole("button", { name: "Save" }).click();
    await expect(page.getByRole("list", { name: "People" }).getByText("By email address")).toBeVisible();
    await expect(page.getByRole("list", { name: "People" }).getByText("Chosen by someone")).toBeVisible();

    await say(page, "Now everything is written, with its authors and dates. Nobody gets a notification about old work.");
    await page.getByRole("button", { name: "Import", exact: true }).click();
    await done();
    await look(page);

    await say(page, "Agents trust nothing that comes from elsewhere. Sam accepts what members wrote, and not what customers did.");
    await page.getByRole("button", { name: "Accept only what members wrote" }).click();
    await expect(page.getByRole("button", { name: "Accept only what members wrote" })).toBeHidden();
    await expect(page.getByText(/^[1-9]\d* texts were accepted/)).toBeVisible();
    await look(page);

    const pulls = (await boss.use("pulls_list", { finished: true })).items as { pull: { id: number; title: string } }[];
    const counted = pulls.find((p) => p.pull.title === "Count every tea in the sum")?.pull;
    await open(page, `pulls/${counted?.id}/code`);
    await expect(page.getByRole("heading", { name: "Count every tea in the sum" }).first()).toBeVisible();
    await page.getByText("Does this also hold for three of them?").first().click();
    await show(page.getByText("Yes, I tried it with five.").first());
    await say(page, "Bram's question from February is still beside the line it is about, with Ada's answer.");
    await look(page);
    const tickets = (await boss.use("tickets_list", { team: "harbour", closed: true })).items as { id: string; title: string }[];
    const wrong = tickets.find((t) => t.title === "Two of the same tea cost as much as one");
    await page.goto(`/${org}/at/ticket:${wrong?.id}`);
    await expect(page.getByText("Noor Vis").first()).toBeVisible();
    await expect(page.getByText("Same with the black tea.")).toBeVisible();
    await say(page, "The ticket it closed is here as well. Noor is still named as the one who reported it.");
    await look(page);

    await say(page, "Next, Slack. Its owner made an export, which is one file.");
    await goTo(page, "Imports");
    await page.getByRole("button", { name: "New import" }).click();
    await form.getByLabel("From").selectOption({ label: "Slack" });
    await form.getByLabel("File", { exact: true }).setInputFiles({ name: "harbour-slack.zip", mimeType: "application/zip", buffer: slackExport() });
    await expect(form.getByText("harbour-slack.zip")).toBeVisible();
    await form.getByRole("button", { name: "Read import" }).click();
    await ready();
    await expect(page.getByText("@Bram I wrote it down.")).toBeVisible();
    const slack = page.url().split("/imports/")[1]?.split("/")[0] ?? "";
    await page.getByRole("button", { name: "Import", exact: true }).click();
    await done();
    await page.getByRole("link", { name: /^Not imported/ }).click();
    await show(page.getByText("Not everyone in it is a member here."));
    await say(page, "One conversation stays behind: a customer was in it who is not a member here.");
    await look(page);
    const channels = (await boss.use("chat_channels", {})).items as { id: string; name: string }[];
    expect(channels.map((c) => c.name)).not.toContain("harbour-money");
    await open(page, `chat/c/${channels.find((c) => c.name === "harbour-shop")?.id}`);
    await expect(page.getByText("The boats are early this year.")).toBeVisible();
    await say(page, "The channel is here, with threads and reactions. The private one is seen only by Ada and Bram, not even by Sam.");
    await look(page);

    const repo = (await boss.use("code_repository", { repo: "harbour-teas" })).id as string;
    await open(page, `workflows/convert?in=repo:${repo}`);
    await expect(page.getByRole("heading", { name: ".github/workflows/test.yml" })).toBeVisible();
    await say(page, "Last, the pipelines. The tests ran on GitHub Actions, and Sam wants them to run here.");
    await expect(page.getByText(/macos/i).first()).toBeVisible();
    await say(page, "The tests become a workflow. A job for a Mac cannot run here, and the page says so.");
    await look(page);
    await page.getByRole("button", { name: "Add 1 workflow on a branch" }).click();
    await expect(page).toHaveURL(/pulls\/new/);
    await say(page, "Sam proposes it like any other change.");
    await page.getByLabel(/^What was asked/).fill("The tests that ran on GitHub Actions run here, on the team's own machine.");
    await page.getByRole("button", { name: /^(Create|Open) pull request/ }).click();
    await expect(page).toHaveURL(/\/pulls\/\d+/);
    const moved = Number(/pulls\/(\d+)/.exec(page.url())?.[1]);
    const runs = async () => (await boss.use("runs_list", { place: `repo:${repo}` })).items as { id: string; state: string; about?: string }[];
    await eventually(async () => (await runs()).find((r) => r.about?.startsWith(`pull:${moved}`))?.state).toBe("succeeded");
    const tried = (await runs()).find((r) => r.about?.startsWith(`pull:${moved}`));
    await open(page, `workflows/run/${tried?.id}`);
    await page.getByRole("button", { name: /^test/ }).click();
    await show(page.getByText(/# pass \d+|pass \d+/).first());
    await say(page, "It ran on the shop's own machine: the same tests that ran on GitHub, on the code that came from there.");
    await look(page);
    await open(page, `pulls/${moved}`);
    await page.getByRole("button", { name: "Merge", exact: true }).click();
    await page.getByRole("alertdialog").getByRole("button", { name: "Merge", exact: true }).click();
    await expect(page.getByRole("heading", { name: "Why it merged" })).toBeVisible();
    await open(page, `imports/${github}/missed`);
    await expect(page.getByRole("list", { name: "Not imported" })).toBeVisible();
    await closer();
    await say(page, "The shop works here now. The list of what stayed behind is kept with the import. GitHub and Slack are stand-ins in this film. The import, the code and the tests are real.");
    await look(page);

    // Exactly what was left behind, and nothing else: whatever is not in this list has to be here.
    expect((await missed(github)).map((m) => `${m.key}: ${m.part ?? ""}`).sort()).toEqual([`${REPO}: discussions`, `${REPO}: settings`, `${REPO}: wiki`, "v0.9: "]);
    expect((await missed(slack)).map((m) => `${m.key}: ${m.part ?? ""}`).sort()).toEqual(["Ada Lund, Noor Vis: ", "Slack: canvases, lists and emoji", "Slack: notices"]);
    for (const m of [...(await missed(github)), ...(await missed(slack))]) expect(m.why, JSON.stringify(m)).not.toBe("");
    expect(there.surprised).toEqual([]);
  } finally {
    runner.stop();
    there.stop();
  }
});
