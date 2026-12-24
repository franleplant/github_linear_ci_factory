import { expect, say, test } from "../film";
import { member } from "../person";
import { open, org } from "../product";
import { Cast, Runner, claimsIn, filming, onScreen, openShop, plain, plan, run, unattended, use } from "./workshop";

const SCENE = `  "a customer buys two of the same tea": async ({ page, say }) => {
    await say("The customer adds a green tea, for 4.50");
    await page.getByRole("button", { name: "Add green tea" }).click();
    await say("And another one");
    await page.getByRole("button", { name: "Add green tea" }).click();
    await say("The page says what to pay for two");
    return \`For two teas of 4.50 the page says: \${await page.locator("#total").textContent()}\`;
  },
};
`;
const TEST = `test("two of the same tea cost twice as much", () => {
  assert.equal(total(add(add([], green), green)), 900);
});
`;
const CRITERIA = ["Two of the same tea cost twice as much as one.", "A customer who adds the same tea twice sees the right sum to pay."];
const CHECK = "two of the same tea cost twice as much";
const FILM = "a customer buys two of the same tea, after";

test("J1: a bug reported in chat is fixed, reviewed, tested and merged, and nobody had to act", { tag: "@film" }, async ({ page, request, browser }) => {
  const nora = await member(browser, "Nora Vidal");
  const ivo = await member(browser, "Ivo Brandt");
  const shop = await openShop(request, "teahouse");
  const { boss, repo } = shop;
  for (const m of [nora, ivo]) await boss.use("access_give", { place: "team:teahouse", to: { member: m.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ivo.id }, level: "manage" });
  const channel = (await boss.use("chat_create_channel", { name: "tea-bugs", purpose: "Tell us what does not work", teams: ["teahouse"] })).id as string;
  await boss.use("chat_add_members", { channel, members: [nora.id] });

  const ticketIn = (told: string) => /ticket:([a-z0-9]+)/.exec(told.slice(told.lastIndexOf("Build what")))?.[1] ?? "";
  const pullIn = (told: string) => Number(/Review pull:(\d+)/.exec(told)?.[1]);
  const messageIn = (told: string) => /Message ([a-z0-9]+) was/.exec(told)?.[1] ?? "";
  let head = "";
  let ticket = "";
  let epoch = 0;
  const says = new Cast(boss, "teahouse-large", [
    {
      when: "You sort bug reports",
      says: [
        (_, told) => ({ thought: "I read the report, and look for tickets about the same thing.", uses: [use("chat.get", { message: messageIn(told) }), use("search.find", { text: "same tea twice" }), use("tickets.list", { team: "teahouse" })] }),
        (_, told) => ({ thought: "Nobody has reported this before.", uses: [use("chat.make_ticket", { message: messageIn(told), team: "teahouse", title: "Two of the same tea cost as much as one" })] }),
        (last) => {
          ticket = /"became":\s*\["(?:ticket:)?([a-z0-9]+)/.exec(plain(last))?.[1] ?? "";
          return { uses: [use("tickets.update", { ticket, type: "bug", priority: 1, criteria: CRITERIA, proof: "accepted" })] };
        },
        (_, told) => ({ uses: [use("chat.post", { conversation: `thread:${messageIn(told)}`, text: `Thank you. Nobody had reported this yet, so I made ticket:${ticket}. Builder starts on it now.` })] }),
        () => ({ uses: [use("tickets.update", { ticket, assignee: builder.agent })] }),
        { uses: [["finish", { outcome: "done", summary: "A new bug. I made a ticket with two criteria and gave it to Builder." }]] },
      ],
    },
    {
      when: "You turn a ticket into a small, finished pull request.",
      says: [
        (_, told) => ({ thought: "First I read what is asked for.", uses: [plan("Make it happen", "Repair it", "Show that it is repaired"), use("tickets.context", { ticket: ticketIn(told) }), use("tickets.claim", { ticket: ticketIn(told) })] }),
        (last, told) => {
          epoch = Number(/"epoch":\s*(\d+)/.exec(plain(last))?.[1]);
          return { uses: [run(`git clone -q $FORGE_URL/git/$FORGE_ORG/teahouse . && git checkout -q -b ${ticketIn(told)}-two-of-the-same && cat src/cart.js test/cart.test.js film/scenes.js`)] };
        },
        {
          thought: "The sum leaves out how many there are. Before I repair it I want to see it happen: a test that fails, and a film of what a customer sees.",
          uses: [
            ["edit", { path: "film/scenes.js", old: "  },\n};\n", new: `  },\n${SCENE}` }],
            run(`cat >> test/cart.test.js <<'END'\n${TEST}END\nnode --test 2>&1 | tail -30`),
            run("npm ci --silent --no-audit --no-fund && node film/film.js . before out/first && grep -o '\"account\":\"[^\"]*\"' out/first/film-before.json", 600),
          ],
        },
        { thought: "Both show it. Now the repair.", uses: [plan("✓ Make it happen", "Repair it", "Show that it is repaired"), ["edit", { path: "src/cart.js", old: "sum + line.price, 0", new: "sum + line.price * line.count, 0" }]] },
        { uses: [run("node --test 2>&1 | tail -12 && node film/film.js . after out/second && grep -o '\"account\":\"[^\"]*\"' out/second/film-after.json", 600)] },
        { thought: "It pays for both now.", uses: [run("git add -A && git commit -q -m 'Count every tea in the sum' && git push -q origin HEAD && git rev-parse HEAD")] },
        (_, told) => ({
          uses: [
            plan("✓ Make it happen", "✓ Repair it", "Show that it is repaired"),
            use("pulls.create", {
              unsure: { least_sure: ["Sums of more than a million are not tested"] },
              repo,
              branch: `${ticketIn(told)}-two-of-the-same`,
              title: "Count every tea in the sum",
              description: "Two of the same tea cost as much as one, because the sum left out how many there are. A test and a film show it, before and after.",
              closes: [ticketIn(told)],
            }),
          ],
        }),
        (last) => ({ uses: [use("evidence.view", { on: `pull:${/"id":\s*(\d+)/.exec(plain(last))?.[1]}` })] }),
        (last) => {
          const ids = claimsIn(last, CRITERIA);
          return {
            uses: [
              use("evidence.link", { repo, claim: ids[0], check: `JUnit/${CHECK}`, reading: "Two green teas of 4.50 come to 9.00." }),
              use("evidence.link", { repo, claim: ids[1], check: `film/${FILM}`, reading: "The film shows a customer adding the same tea twice, and the page asking for 9.00." }),
            ],
          };
        },
        (_, told) => ({
          uses: [
            plan("✓ Make it happen", "✓ Repair it", "✓ Show that it is repaired"),
            use("tickets.note", { ticket: ticketIn(told), epoch, progress: "The sum counts every tea now. A test and a film show it.", findings: "The page shows the price of one next to each line. That is not part of this ticket.", next: "Nothing, once it has merged." }),
            ["finish", { outcome: "done", summary: "Two of the same tea now cost twice as much. A test and a film show both criteria.", tests: "passed" }],
          ],
        }),
      ],
    },
    {
      when: "You review a change so that people have less to read",
      says: [
        (_, told) => ({ thought: "What is it for, and what does it change?", uses: [use("pulls.get", { pull: pullIn(told) }), run("git clone -q $FORGE_URL/git/$FORGE_ORG/teahouse .")] }),
        (last) => {
          head = /"head":\s*"([0-9a-f]{40})"/.exec(plain(last))?.[1] ?? "";
          return { thought: "I look for a case that it gets wrong: more than two, and different teas together.", uses: [run(`git checkout -q ${head} && git diff origin/main --stat && node --test 2>&1 | tail -12 && node -e 'import("./src/cart.js").then(({add,total})=>{const g={name:"g",price:450},b={name:"b",price:380};const c=[g,g,g,b,b].reduce(add,[]);if(total(c)!==3*450+2*380)throw new Error("wrong: "+total(c));console.log("three and two: right")})'`)] };
        },
        (_, told) => ({ uses: [use("evidence.view", { on: `pull:${pullIn(told)}` })] }),
        (last, told) => {
          // The checks run on machines meanwhile.
          const [test, film] = claimsIn(last, CRITERIA);
          const now = plain(last);
          if (!now.includes(`JUnit/${CHECK}`) || !now.includes(`film/${FILM}`) || !/2 (of 2 )?claims are supported/.test(now)) return undefined;
          const on = `pull:${pullIn(told)}`;
          return { thought: "Both checks say what the criteria mean.", uses: [use("evidence.accept_match", { on, claim: test, check: `JUnit/${CHECK}` }), use("evidence.accept_match", { on, claim: film, check: `film/${FILM}` })] };
        },
        (_, told) => ({ uses: [use("pulls.approve", { pull: pullIn(told), head, text: "It counts right for three and two teas as well. The test failed without the repair." })] }),
        { uses: [["finish", { outcome: "done", summary: "I found nothing wrong, also with other numbers of teas. I approved it.", tests: "passed" }]] },
      ],
    },
  ]);
  await says.start();

  const { builder } = await unattended(request, shop, "teahouse-large", onScreen(request, ivo), [{ paths: [], at_least: "demonstrated" }]);
  const desk = await boss.use("agents_save", {
    text: `name = "Desk"\nabout = "Turns bug reports into tickets"\nmodel = "teahouse-large"\ntools = ["chat.*", "tickets.*", "search.find"]\nmay = { read = ["org"], write = ["team:teahouse", "channel:${channel}"] }\nlimits = { dollars = 1 }\ninstructions = "You sort bug reports. Look for a ticket about the same thing. If there is none, make one, say in the thread which, and give it to Builder."`,
  });
  const turnOn = async (text: string) => boss.use("workflows_turn_on", { workflow: (await boss.use("workflows_save", { place: "team:teahouse", text })).id });
  await turnOn(`name = "Bug reports become tickets"
on = [{ event = "message.posted", place = "channel:${channel}", when = "event.data.conversation == 'channel:${channel}' && event.data.automatic == false" }]
may = { read = ["org"], write = ["team:teahouse", "channel:${channel}"] }
[[steps]]
id = "sort"
name = "Make the ticket"
agent = { agent = "${desk.agent.id}", task = "Message {{ event.data.message }} was written in {{ event.data.conversation }}." }`);
  await turnOn(`name = "Show who reported it what was fixed"
on = [{ event = "pull.merged", place = "repo:${repo}" }]
may = { write = ["channel:${channel}"], read = ["team:teahouse", "repo:${repo}"] }
[[steps]]
id = "pull"
name = "Find the ticket"
act = { op = "pulls.get", input = { pull = "{{ event.data.pull }}" } }
[[steps]]
id = "report"
name = "Find the report"
act = { op = "chat.linked", input = { object = "ticket:{{ steps.pull.output.pull.closes.0 }}" } }
[[steps]]
id = "films"
name = "Find the films"
act = { op = "evidence.view", input = { on = "{{ event.subject }}" } }
[[steps]]
id = "tell"
name = "Answer in the thread"
act = { op = "chat.post", input = { conversation = "{{ steps.report.output.items.0.message.conversation }}", text = """
This is repaired and merged in {{ event.subject }}. Before:
evidence:{{ steps.films.output.scenes.0.before.evidence }}
And now:
evidence:{{ steps.films.output.scenes.0.after.evidence }}""" } }`);
  const runner = await Runner.start(boss, "org");
  try {
    await page.context().addCookies(nora.cookies);
    await open(page, `chat/c/${channel}`);
    await say(page, "Nora works in the shop. She writes in a channel that something is wrong, and that is all she does.");
    await page.getByRole("textbox", { name: "Write to tea-bugs" }).fill("When I add the same tea twice, the page asks me to pay for one only.");
    await page.keyboard.press("Enter");
    const message = page.locator(".message", { hasText: "asks me to pay for one only" }).first();
    await expect(message).toBeVisible();

    await message.getByRole("link", { name: /1 reply/ }).click({ timeout: 60_000 });
    const thread = page.getByRole("region", { name: "Thread" });
    const answer = thread.getByRole("article", { name: /^Desk/ });
    await expect(answer).toContainText("Nobody had reported this yet");
    await say(page, "An agent looked whether somebody had reported it before. Nobody had, so it made a ticket and answers with a link.");
    await answer.getByRole("link", { name: /Two of the same tea/ }).first().click();
    await expect(page.getByRole("heading", { name: "Acceptance criteria" })).toBeVisible();
    for (const c of CRITERIA) await expect(page.getByRole("listitem").filter({ hasText: c }).first()).toBeVisible();
    await say(page, "The ticket says what has to be true in the end, and what Nora wrote.");

    await page.getByRole("link", { name: "Agents", exact: true }).first().click();
    const work = page.getByRole("listitem").filter({ has: page.getByRole("link", { name: /^Ticket Two of the same tea/ }) });
    await say(page, "A second agent, Builder, has the ticket now. Everybody can see what agents work on.");
    await work.first().getByRole("link").first().click();
    const steps = page.getByRole("dialog").or(page.locator("#main"));
    await expect(steps.getByText("Make it happen").first()).toBeVisible({ timeout: 30_000 });
    await say(page, "First it makes the bug happen, with a test that fails and a film of what a customer sees. Then it repairs it.");
    await expect(page.getByText("Two of the same tea now cost twice as much.").first()).toBeVisible({ timeout: 180_000 });
    await say(page, "It is done, and says so in one sentence.");
    await page.keyboard.press("Escape");

    const { items: [made] } = await boss.use("pulls_list", { repo });
    await page.goto(`/${org}/pulls/${made.pull.id}`);
    await expect(page.getByRole("heading", { name: "Count every tea in the sum" })).toBeVisible();
    await say(page, "This is its pull request. A third agent, Reviewer, checks it. Ivo answers for that one, so nobody judges the work of their own agent.");
    const why = page.locator("section", { has: page.getByRole("heading", { name: "Why it merged" }) }).last();
    await expect(why).toContainText("by itself", { timeout: 240_000 });
    await say(page, "It merged, and nobody pressed anything.");
    for (const rule of ["1 approval was needed. Given by", "Agent for Ivo Brandt", "The policy for merging without a person covered it", "The merge queue tested it", "These checks passed on exactly the files that merged: test"])
      await expect(why).toContainText(rule);
    await say(page, "It says which rules allowed that: a review, the team's policy for small changes, and a test of exactly what merged.");
    await page.getByRole("heading", { name: "Claims" }).scrollIntoViewIfNeeded();
    for (const [c, strength] of CRITERIA.map((c, i) => [c, ["Tested", "Demonstrated"][i] ?? ""] as const))
      await expect(page.getByRole("listitem").filter({ hasText: c }).filter({ hasText: strength }).first()).toBeVisible();
    await say(page, "What the ticket asked for is what it claims, and each claim has something behind it.");
    await page.getByRole("button", { name: "Play both" }).first().click();
    await say(page, "Before, two teas cost 4.50. Now they cost 9.00.");
    if (filming) await page.waitForTimeout(5000);

    await page.goto(`/${org}/chat/c/${channel}`);
    await say(page, "And Nora? She is told where she asked.");
    await page.getByRole("link", { name: /2 replies/ }).click();
    const told = thread.getByRole("article").last();
    await expect(told).toContainText("This is repaired and merged in");
    // The films of what she reported, and not of something else that the change was filmed for.
    await expect(told.getByRole("link", { name: "a customer buys two of the same tea, before" }).first()).toBeVisible();
    await expect(told.getByRole("link", { name: "a customer buys two of the same tea, after" }).first()).toBeVisible();
    await told.getByRole("button", { name: "Play" }).last().click();
    await say(page, "The answer has both films, so she sees for herself that it works.");
    if (filming) await page.waitForTimeout(4000);
    await expect(thread.getByRole("link", { name: /Two of the same tea.*Done/ }).first()).toBeVisible();
    await say(page, "The ticket closed by itself. In this film a script stood in for the model. All the work was real.");

    // Nobody did any of it: after Nora's message everything was done by a run.
    const { pull } = await boss.use("pulls_get", { pull: made.pull.id });
    expect(pull.state).toBe("merged");
    expect(pull.landed.automatic).toBe(true);
    expect(pull.landed.bypass).toBeNull();
    expect(pull.author.run).toBeTruthy();
    const said = JSON.stringify(says.heard);
    expect(said, "The new test failed before the repair").toContain(`✖ ${CHECK}`);
  } finally {
    runner.stop();
    await says.stop();
  }
});
