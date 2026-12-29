import { begin, expect, quick, say, test } from "../film";
import { member } from "../person";
import { open, org } from "../product";
import { Cast, Runner, claimsIn, filming, onScreen, openShop, plain, plan, run, unattended, use } from "../journeys/workshop";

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

test.use({ full: false });
test("a bug reported in chat is repaired, reviewed and merged", { tag: "@film" }, async ({ page, request, browser }) => {
  const nora = await member(browser, "Nora Vidal");
  const ivo = await member(browser, "Ivo Brandt");
  const shop = await openShop(request, "checkout");
  const { boss, repo } = shop;
  for (const m of [nora, ivo]) await boss.use("access_give", { place: "team:checkout", to: { member: m.id }, level: "write" });
  await boss.use("access_give", { place: `repo:${repo}`, to: { member: ivo.id }, level: "manage" });
  const channel = (await boss.use("chat_create_channel", { name: "tea-bugs", purpose: "Tell us what does not work", teams: ["checkout"] })).id as string;
  await boss.use("chat_add_members", { channel, members: [nora.id, ivo.id] });
  // What was said before, so that this is a channel that people use.
  await onScreen(request, ivo).use("chat_post", { conversation: `channel:${channel}`, text: "Good morning! The spring teas are on the page since yesterday. Tell us here if anything looks wrong." });
  await onScreen(request, nora).use("chat_post", { conversation: `channel:${channel}`, text: "The new pictures look lovely, and customers ask about the green one already." });

  const ticketIn = (told: string) => /ticket:([a-z0-9]+)/.exec(told.slice(told.lastIndexOf("Build what")))?.[1] ?? "";
  const pullIn = (told: string) => Number(/Review pull:(\d+)/.exec(told)?.[1]);
  const messageIn = (told: string) => /Message ([a-z0-9]+) was/.exec(told)?.[1] ?? "";
  let head = "";
  let ticket = "";
  let epoch = 0;
  const says = new Cast(boss, "checkout-large", [
    {
      when: "You sort bug reports",
      says: [
        (_, told) => ({ thought: "I read the report, and look for tickets about the same thing.", uses: [use("chat.get", { message: messageIn(told) }), use("search.find", { text: "same tea twice" }), use("tickets.list", { team: "checkout" })] }),
        (_, told) => ({ thought: "Nobody has reported this before.", uses: [use("chat.make_ticket", { message: messageIn(told), team: "checkout", title: "Two of the same tea cost as much as one" })] }),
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
          return { uses: [run(`git clone -q $FORGE_URL/git/$FORGE_ORG/checkout . && git checkout -q -b ${ticketIn(told)}-two-of-the-same && cat src/cart.js test/cart.test.js film/scenes.js`)] };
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
        (_, told) => ({ thought: "What is it for, and what does it change?", uses: [use("pulls.get", { pull: pullIn(told) }), run("git clone -q $FORGE_URL/git/$FORGE_ORG/checkout .")] }),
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

  const { builder } = await unattended(request, shop, "checkout-large", onScreen(request, ivo), [{ paths: [], at_least: "demonstrated" }]);
  const desk = await boss.use("agents_save", {
    text: `name = "Desk"\nabout = "Turns bug reports into tickets"\nmodel = "checkout-large"\ntools = ["chat.*", "tickets.*", "search.find"]\nmay = { read = ["org"], write = ["team:checkout", "channel:${channel}"] }\nlimits = { dollars = 1 }\ninstructions = "You sort bug reports. Look for a ticket about the same thing. If there is none, make one, say in the thread which, and give it to Builder."`,
  });
  const turnOn = async (text: string) => boss.use("workflows_turn_on", { workflow: (await boss.use("workflows_save", { place: "team:checkout", text })).id });
  await turnOn(`name = "Bug reports become tickets"
on = [{ event = "message.posted", place = "channel:${channel}", when = "event.data.conversation == 'channel:${channel}' && event.data.automatic == false" }]
may = { read = ["org"], write = ["team:checkout", "channel:${channel}"] }
[[steps]]
id = "sort"
name = "Make the ticket"
agent = { agent = "${desk.agent.id}", task = "Message {{ event.data.message }} was written in {{ event.data.conversation }}." }`);
  await turnOn(`name = "Show who reported it what was fixed"
on = [{ event = "pull.merged", place = "repo:${repo}" }]
may = { write = ["channel:${channel}"], read = ["team:checkout", "repo:${repo}"] }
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
    const box = page.getByRole("textbox", { name: "Write to tea-bugs" });
    await expect(box).toBeVisible();
    begin(page);
    await say(page, "Nora works in the shop. She writes in the chat that something is wrong. That is all she does.");
    await box.fill("When I add the same tea twice, the page asks me to pay for one only.");
    await page.keyboard.press("Enter");
    const message = page.locator(".message", { hasText: "asks me to pay for one only" }).first();
    await quick(page, () => expect(message.getByRole("link", { name: /1 reply/ })).toBeVisible({ timeout: 60_000 }));
    await message.getByRole("link", { name: /1 reply/ }).click();
    const thread = page.getByRole("region", { name: "Thread" });
    const answer = thread.getByRole("article", { name: /^Desk/ });
    await expect(answer).toContainText("Nobody had reported this yet");
    await say(page, "An agent checks whether it was reported before, makes a ticket, and answers with a link to it.");
    await answer.getByRole("link", { name: /Two of the same tea/ }).first().click();
    await expect(page.getByText(CRITERIA[1] ?? "").first()).toBeVisible();
    await say(page, "The ticket says what has to be true in the end.");

    const doing = async () => (await boss.use("runs_list", { open: true })).items.find((r: { name: string }) => r.name === "Ticket to pull request");
    await expect.poll(doing).toBeTruthy();
    await open(page, `workflows/run/${(await doing()).id}`);
    await say(page, "A second agent, Builder, is on it already. Anyone can watch it work.");
    await say(page, "It makes the bug happen first, with a failing test and a film. Then it repairs it.");
    await quick(page, () => expect(page.getByText("Two of the same tea now cost twice as much.").first()).toBeVisible({ timeout: 180_000 }));

    const { items: [made] } = await boss.use("pulls_list", { repo });
    await page.goto(`/${org}/pulls/${made.pull.id}`);
    await expect(page.getByRole("heading", { name: "Count every tea in the sum" })).toBeVisible();
    await quick(page, () => expect.poll(async () => (await boss.use("pulls_get", { pull: made.pull.id })).pull.state, { timeout: 240_000 }).toBe("merged"));
    await say(page, "A third agent reviewed it, the tests passed, and it merged by itself. The team's rules allow that for small changes.");
    const play = page.getByRole("button", { name: "Play both" }).first();
    await play.evaluate((e) => e.scrollIntoView({ block: "end" }));
    await page.mouse.move(700, 350);
    await page.mouse.wheel(0, 90);
    // Both have to be there before they play.
    await expect.poll(() => page.locator("video").evaluateAll((all) => all.slice(0, 2).every((v) => (v as HTMLVideoElement).readyState >= 2))).toBe(true);
    await play.click();
    await say(page, "The proof is a film from before and one from after. Two teas cost 4.50, and now 9.00.");
    await page.waitForTimeout(filming ? 4000 : 0);

    await page.goto(`/${org}/chat/c/${channel}`);
    await say(page, "And Nora gets her answer where she asked.");
    await page.getByRole("link", { name: /2 replies/ }).click();
    const told = thread.getByRole("article").last();
    await expect(told).toContainText("This is repaired and merged in");
    await told.getByRole("button", { name: "Play" }).last().click();
    await say(page, "From one message to a merged and tested repair, and nobody had to do anything in between.");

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
