import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, look, say, test } from "../film";
import { member } from "../person";
import { Agent, asSam, goTo, open, org, signIn } from "../product";
import { OURS, Ours } from "./ours";
import { Cast, Runner, claimsIn, equipped, eventually, filming, landing, onScreen, plain, plan, readyMade, run, use } from "./workshop";

const ours = join(import.meta.dirname, "../../..");
const NAME = OURS.split("/")[1] ?? "";
const REPORT = "The help says that a schedule can be 0 9 * * mon-fri. If I write that, the page repeats it, and does not say Monday to Friday.";
const CRITERION = "A schedule with names of days is put into words, as one with numbers is.";
const CHECK = "days can be named, as in what the server suggests";
const TEST = `
test("${CHECK}", () => {
  assert.deepEqual(readSchedule("0 9 * * mon-fri"), readSchedule("0 9 * * 1-5"));
  assert.deepEqual(readSchedule("0 9 * * SAT,sun"), readSchedule("0 9 * * 6,0"));
  assert.equal(readSchedule("0 9 * * someday"), undefined);
});
`;

test("Plumbline carries its own development", { tag: "@film" }, async ({ page, request, browser }) => {
  test.setTimeout(filming ? 2_400_000 : 1_800_000);
  const boss = Agent.owner(request);
  // With a key that may read public repositories, GitHub is asked directly.
  const real = process.env.OWN_KEY;
  const copy = real ? undefined : new Ours();
  const address = await copy?.start();
  const lena = await member(browser, "Lena Ortiz");
  await boss.use("access_create_team", { handle: "plumbline", name: "Plumbline" });
  await signIn(page);
  await say(page, "Plumbline is developed on GitHub. Here it moves into itself: the code with all its history, and every pull request.");
  await goTo(page, "Imports");
  await page.getByRole("button", { name: "New import" }).click();
  const form = page.getByRole("dialog");
  await form.getByLabel("From").selectOption({ label: "GitHub" });
  await form.locator("summary", { hasText: "Name and address" }).click();
  if (address) await form.getByRole("textbox", { name: /^Address/ }).fill(address);
  await form.getByLabel("Key", { exact: true }).fill(real ?? copy?.key ?? "");
  await form.getByLabel("Repositories").fill(OURS);
  await form.getByLabel("Into the team").selectOption({ label: "Plumbline" });
  await form.getByRole("textbox", { name: /^Name/ }).fill("Plumbline's GitHub");
  await form.getByRole("button", { name: "Read import" }).click();
  await expect(page.getByText("Ready to look at").first()).toBeVisible({ timeout: 900_000 });
  await say(page, "This is the real repository. Plumbline has read it, and says what it found and what cannot come along.");
  await look(page);
  await page.getByRole("button", { name: "Import", exact: true }).click();
  await expect(page.getByText("Imported", { exact: true }).first()).toBeVisible({ timeout: 900_000 });
  await say(page, "Now it is here. Agents trust nothing that comes from elsewhere, so Sam accepts it: this is the team's own work.");
  await page.getByRole("button", { name: "Accept all of it" }).click();
  await expect(page.getByText(/^\d+ texts? w(as|ere) accepted/)).toBeVisible({ timeout: 120_000 });
  await look(page);

  const { items: repos } = await boss.use("code_repositories", {});
  const repo = (repos as { id: string; name: string }[]).find((r) => r.name === NAME)?.id ?? "";
  await boss.use("access_give", { place: `repo:${repo}`, to: { team: "plumbline" }, level: "write" });
  await boss.use("access_give", { place: "team:plumbline", to: { member: lena.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: lena.id }, level: "manage" });
  await open(page, "pulls/finished");
  await expect(page.getByRole("list", { name: "Pull requests" }).getByRole("listitem").first()).toBeVisible({ timeout: 60_000 });
  await look(page);
  await page.screenshot({ path: "../evidence-out/own-pulls.png" });

  // The version under test, which has the workflow with its checks. GitHub's may be a few commits
  // behind or ahead.
  const url = new URL(process.env.E2E_URL ?? "");
  url.username = "sam";
  url.password = process.env.E2E_TOKEN ?? "";
  const git = (...args: string[]) => execFileSync("git", args, { cwd: ours, encoding: "utf8", stdio: "pipe" }).trim();
  const there = `${url}git/${org}/${NAME}.git`;
  // The repair is in this repository since, so the mistake is put back first, to be found again.
  const before = { ...process.env, GIT_INDEX_FILE: join(tmpdir(), `own-${process.pid}`) };
  const aside = (...args: string[]) => execFileSync("git", args, { cwd: ours, encoding: "utf8", stdio: "pipe", env: before }).trim();
  aside("read-tree", "HEAD");
  aside("apply", "--cached", "--reverse", "web/e2e/journeys/own.patch");
  const start = aside("-c", "user.name=Sam", "-c", "user.email=sam@example.com", "commit-tree", aside("write-tree"), "-p", "HEAD", "-m", "Put back that names of days are not read");
  git("push", "-q", "--force", there, `${start}:refs/heads/main`);
  await expect(async () => {
    const [file] = (await boss.use("workflows_in_code", { repo })).files as { workflow: string; waits?: { version: number } }[];
    expect(file?.waits).toBeTruthy();
    await asSam(request, "workflows_accept", { workflow: file?.workflow, version: file?.waits?.version });
  }).toPass({ timeout: 30_000 });

  const channel = (await boss.use("chat_create_channel", { name: "plumbline-bugs", purpose: "What does not work in Plumbline", teams: ["plumbline"] })).id as string;
  const messageIn = (told: string) => /mentioned in message (\S+) of/.exec(told)?.[1] ?? "";
  const pullIn = (told: string) => Number(/Review pull:(\d+)/.exec(told)?.[1]);
  let ticket = "";
  let epoch = 0;
  let pull = 0;
  let head = "";
  const says = new Cast(boss, "plumbline-large", [
    {
      when: "Someone mentioned you in a conversation about something that does not work",
      says: [
        (_, told) => ({ thought: "I read the report, and look for tickets about the same thing.", uses: [plan("Understand the report", "Repair it", "Show that it is repaired"), use("chat.get", { message: messageIn(told) }), use("search.find", { text: "schedule mon-fri" })] }),
        (_, told) => ({ thought: "Nobody has reported this before.", uses: [use("chat.make_ticket", { message: messageIn(told), team: "plumbline", title: "A schedule with names of days is not put into words" })] }),
        (last, told) => {
          ticket = /"became":\s*\["(?:ticket:)?([a-z0-9]+)/.exec(plain(last))?.[1] ?? "";
          return { uses: [use("tickets.update", { ticket, type: "bug", priority: 2, criteria: [CRITERION], proof: "accepted" }), use("tickets.claim", { ticket }), use("chat.post", { conversation: `thread:${messageIn(told)}`, text: `Thank you. I made ticket:${ticket} and am working on it.` })] };
        },
        (last) => {
          epoch = Number(/"epoch":\s*(\d+)/.exec(plain(last))?.[1]);
          return { thought: "Now the code.", uses: [run(`git clone -q $FORGE_URL/git/$FORGE_ORG/${NAME} . && git checkout -q -b ${ticket}-days-by-name && git log --oneline | wc -l && cat web/src/areas/workflows/cron.ts web/check/cron.test.ts`, 600)] };
        },
        {
          thought: "The server takes names of days, and what it says when a schedule is wrong suggests them. This file reads numbers only, and a test even says that MON is left as it is. I write down what should happen, and see it fail.",
          uses: [["edit", { path: "web/check/cron.test.ts", old: '"0 9 * * MON", ', new: '"0 9 * * MO", ' }], run(`cat >> web/check/cron.test.ts <<'END'\n${TEST}END\nnode --test web/check/cron.test.ts 2>&1 | tail -40`)],
        },
        {
          thought: "It fails for the reason I expected. Now the repair.",
          uses: [
            ["edit", { path: "web/src/areas/workflows/cron.ts", old: "  const days = values(weekDay, 0, 7);", new: "  const days = values(weekDay.replace(/[a-z]+/gi, (name) => String(DAYS.indexOf(name.toLowerCase()))), 0, 7);" }],
            ["edit", { path: "web/src/areas/workflows/cron.ts", old: "/** What a schedule says,", new: '/** Their names, as the server reads them in crates/workflows/src/schedule.rs. */\nconst DAYS = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];\n\n/** What a schedule says,' }],
            run("node --test web/check/cron.test.ts 2>&1 | tail -20"),
          ],
        },
        { thought: "All tests of schedules pass.", uses: [run("git add -A && git commit -q -m 'Put a schedule with names of days into words' && git push -q origin HEAD && git rev-parse HEAD", 600)] },
        () => ({
          uses: [
            use("pulls.create", {
              repo,
              branch: `${ticket}-days-by-name`,
              title: "Put a schedule with names of days into words",
              description: "The server reads mon-fri, and suggests it when a schedule is wrong, but the page repeated the five fields. It says Monday to Friday now. A test said that MON is left as it is, and that was the mistake.",
              closes: [ticket],
              unsure: { least_sure: ["Names of months are still shown as they were written"] },
            }),
          ],
        }),
        (last) => {
          pull = Number(/"id":\s*(\d+)/.exec(plain(last))?.[1]);
          return { uses: [use("evidence.view", { on: `pull:${pull}` })] };
        },
        (last) => ({ uses: [use("evidence.link", { repo, claim: claimsIn(last, [CRITERION])[0], check: `JUnit/${CHECK}`, reading: "mon-fri reads as 1-5, and SAT,sun as 6,0." })] }),
        (_, told) => ({
          uses: [
            plan("✓ Understand the report", "✓ Repair it", "✓ Show that it is repaired"),
            use("tickets.note", { ticket, epoch, progress: "Schedules with names of days are put into words. A test shows it.", next: "Nothing, once it has merged." }),
            use("chat.post", { conversation: `thread:${messageIn(told)}`, text: `The page read only numbers of days. pull:${pull} repairs it, with a test that failed before.` }),
            ["finish", { outcome: "done", summary: "A schedule such as mon-fri now says Monday to Friday. A test failed before the repair and passes now.", produced: [`ticket:${ticket}`, `pull:${pull}`], tests: "passed" }],
          ],
        }),
      ],
    },
    {
      when: "You review a change so that people have less to read",
      says: [
        (_, told) => ({ thought: "What is it for, and what does it change?", uses: [use("pulls.get", { pull: pullIn(told) }), run(`git clone -q $FORGE_URL/git/$FORGE_ORG/${NAME} .`, 600)] }),
        (last) => {
          head = /"head":\s*"([0-9a-f]{40})"/.exec(plain(last))?.[1] ?? "";
          return { thought: "I look for a schedule that it now reads wrong.", uses: [run(`git checkout -q ${head} && git diff origin/main && node --test web/check/cron.test.ts 2>&1 | tail -12 && node -e 'import("./web/src/areas/workflows/cron.ts").then(({readSchedule: r})=>{for (const s of ["0 9 * * fri-mon","0 9 * * -","0 9 * * monday","0 9 * * 1-","0 9 mon * *"]) if (r(s) !== undefined) throw new Error("wrong: " + s); console.log("five that must not be read: right")})'`)] };
        },
        (_, told) => ({ uses: [use("evidence.view", { on: `pull:${pullIn(told)}` })] }),
        (last, told) => {
          const now = plain(last);
          if (!now.includes(`JUnit/${CHECK}`) || !now.includes("The claim is supported")) return undefined;
          return { thought: "The check says what the criterion means.", uses: [use("evidence.accept_match", { on: `pull:${pullIn(told)}`, claim: claimsIn(last, [CRITERION])[0], check: `JUnit/${CHECK}` })] };
        },
        (_, told) => ({ uses: [use("pulls.approve", { pull: pullIn(told), head, text: "It reads names as the server does, and still leaves five that it must not read. The new test failed without the repair." })] }),
        { uses: [["finish", { outcome: "done", summary: "I found nothing wrong, also with schedules that must not be read. I approved it.", tests: "passed" }]] },
      ],
    },
  ]);
  await says.start();
  await readyMade(boss, "chat-bug", { team: "team:plumbline", repo: `repo:${repo}`, channel: `channel:${channel}` }, equipped("plumbline-large", "Fixer"));
  await landing(request, { repo, team: "plumbline" }, "plumbline-large", onScreen(request, lena), "web", [{ paths: [], at_least: "tested" }]);
  const runner = await Runner.start(boss, "org");
  try {
    await open(page, `chat/c/${channel}`);
    await say(page, "Plumbline has a real mistake. Its help suggests a schedule that its own page cannot put into words. Sam tells an agent.");
    const box = page.getByRole("textbox", { name: "Write to plumbline-bugs" });
    await box.pressSequentially("@Fixer");
    await page.getByRole("option", { name: /Fixer/ }).first().click();
    await box.pressSequentially(` ${REPORT}`);
    await page.keyboard.press("Enter");
    const message = page.locator(".message", { hasText: "does not say Monday to Friday" }).first();
    await message.getByRole("link", { name: /repl(y|ies)/ }).click({ timeout: 60_000 });
    const thread = page.getByRole("region", { name: "Thread" });
    await expect(thread).toContainText("am working on it");
    await say(page, "It makes a ticket, writes a test that fails, and repairs it, in a container with Plumbline's own code.");
    await expect(thread).toContainText("The page read only numbers of days", { timeout: 600_000 });
    await eventually(async () => pull, 10).toBeGreaterThan(0);
    await open(page, `pulls/${pull}`);
    await expect(page.getByRole("heading", { name: "Put a schedule with names of days into words" })).toBeVisible();
    await say(page, "This is its pull request. Another agent, for which Lena answers, reviews it. Plumbline's own checks run on what would be on main.");
    const weaker = page.locator("details", { hasText: "what a short sentence cannot say is left as it is" }).first();
    await expect(weaker).toBeVisible();
    await say(page, "Plumbline says that an older test expects something else now. No check can judge that, so a person has to.");
    const accept = weaker.getByRole("button", { name: "Accept weakened check" });
    if (!(await accept.isVisible())) await weaker.locator("summary").click();
    await look(page);
    await page.screenshot({ path: "../evidence-out/own-warning.png" });
    await accept.click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Why this is right").pressSequentially("That test held the mistake: MON is a day. MO is none, so it is still left as it is.");
    await dialog.getByRole("button", { name: "Accept weakened check" }).click();
    await expect(weaker).toContainText("Accepted by");
    const why = page.locator("section", { has: page.getByRole("heading", { name: "Why it merged" }) }).last();
    await expect(why).toContainText("by itself", { timeout: 900_000 });
    await expect(why).toContainText("These checks passed on exactly the files that merged: web");
    await say(page, "Then it merged by itself, after the review and after the checks passed on exactly those files.");
    await look(page);
    await page.screenshot({ path: "../evidence-out/own-merged.png", fullPage: true });
    // The change itself, to look at. The first time, it went from there into this repository.
    git("fetch", "-q", there, "main");
    const made = git("diff", start, "FETCH_HEAD");
    expect(`${made}\n`).toBe(readFileSync(join(import.meta.dirname, "own.patch"), "utf8"));
    mkdirSync(join(ours, "evidence-out"), { recursive: true });
    writeFileSync(join(ours, "evidence-out/own-change.patch"), `${made}\n`);
    await say(page, "In this film a script stood in for the model. The mistake, the code, the checks and the repair are Plumbline's own.");
  } finally {
    runner.stop();
    await says.stop();
    copy?.stop();
  }
});
