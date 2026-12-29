import { begin, expect, look, quick, say, test } from "../film";
import { Project } from "../git";
import { Agent, open, org, signIn } from "../product";
import { Cast, after, equipped, filming, openShop, readyMade, use } from "../journeys/workshop";

const GOAL = "Every tea we sell has a page of its own";
const REGIONS: Record<string, string[]> = {
  Assam: ["Halmari", "Mangalam", "Doomni", "Bokel"],
  Ceylon: ["Dimbula", "Uva", "Nuwara Eliya", "Kandy"],
  Darjeeling: ["Castleton", "Margaret's Hope", "Jungpana", "Makaibari"],
  Fujian: ["Tie Guan Yin", "Silver Needle", "Da Hong Pao", "White Peony"],
  Uji: ["Gyokuro", "Matcha", "Sencha"],
  Shizuoka: ["Hojicha", "Genmaicha", "Bancha"],
  Taiwan: ["Dong Ding", "Alishan", "Oriental Beauty"],
  Yunnan: ["Dian Hong", "Pu Erh", "Golden Monkey"],
};
const slug = (name: string) => name.toLowerCase().replaceAll(/\W+/g, "-");
/** Ten that can start at once, 28 that wait on two of those, and two at the end. */
const FIRST = [...Object.keys(REGIONS).map((r) => ({ name: slug(r), title: `Describe where ${r} teas grow` })), { name: "layout", title: "Agree on what a tea page shows" }, { name: "photos", title: "Say how photos of teas are taken" }];
const PAGES = Object.entries(REGIONS).flatMap(([r, teas]) => teas.map((tea) => ({ name: slug(tea), title: `Write the page of ${tea}`, blocked_by: [`$${slug(r)}`, "$layout"] })));
const LAST = [
  { name: "index", title: "List all teas on one page", blocked_by: PAGES.map((p) => `$${p.name}`) },
  { name: "news", title: "Tell customers about the new pages", blocked_by: ["$index"] },
];
const PLAN = [...FIRST, ...PAGES, ...LAST];
const NAMES = ["Ada", "Ben", "Cleo", "Dov", "Eli", "Fay", "Gil", "Hana", "Ines", "Kai"];

type Held = { id: string; title: string; hold: { epoch: number } };

test.use({ full: false });
test("a goal becomes tickets, and ten agents finish them", { tag: "@film" }, async ({ page, request }) => {
  const { boss, repo, team } = await openShop(request, "catalogue");
  const waiting = async () => (await boss.use("runs_list", { place: `repo:${repo}`, open: true })).items as { id: string }[];
  const says = new Cast(boss, "catalogue-large", [
    {
      when: "You break a goal into tickets",
      says: [
        (_, told) => ({ uses: [use("tickets.list", { team }), use("proposals.get", { proposal: after(told, /proposal:([a-z0-9]+)/) })] }),
        (_, told) => ({ uses: [use("proposals.write", { proposal: after(told, /proposal:([a-z0-9]+)/), remarks: "Ten tickets can start at once. Each page waits only on its region and on the layout. Prices are left out: they are on the shop's page already.", changes: PLAN.map((create) => ({ create })) })] }),
        { uses: [["finish", { outcome: "done", summary: "Forty tickets, ten of which can start at once." }]] },
      ],
    },
  ]);
  await says.start();
  await readyMade(boss, "goal-to-tickets", { team: `team:${team}` }, (text) => equipped("catalogue-large")(text).replace(/\n\[machine\][^[]*$/, "\n"));
  const swarm = await Promise.all(NAMES.map(async (name) => {
    const agent = await Agent.join(request, name, team);
    await boss.use("access_give", { place: `repo:${repo}`, to: { member: agent.id }, level: "write" });
    return { name, agent };
  }));
  const pages = new Map(swarm.map(({ name, agent }) => [name, new Project("catalogue", name, agent.token)]));

  try {
    await signIn(page);
    await open(page, `tickets/${team}/proposals`);
    await expect(page.getByRole("button", { name: "Break down a goal" })).toBeVisible();
    begin(page);
    await say(page, "A small tea shop runs on Plumbline. Sam wants a page for every tea, and says only that.");
    await page.getByRole("button", { name: "Break down a goal" }).click();
    await page.getByRole("textbox", { name: "What should be true" }).fill(GOAL);
    await page.getByRole("combobox", { name: "Who should propose" }).selectOption({ label: "Planner" });
    await page.getByRole("button", { name: "Ask for a proposal" }).click();
    await quick(page, () => expect(page.getByRole("heading", { name: "Tell customers about the new pages" })).toBeVisible({ timeout: 30_000 }));
    await say(page, "An agent proposes forty tickets, and which has to wait for which. Nothing exists until Sam says yes.");
    await page.getByRole("button", { name: "Create these tickets" }).click();
    await expect(page.getByRole("heading", { name: "What it became" })).toBeVisible();
    const all = async (closed = false) => (await boss.use("tickets_list", { team, closed, limit: 500, _request: { full: true } })).items as { id: string; title: string; category: string; found_while?: string }[];
    expect((await all()).length).toBe(40);

    await open(page, `tickets/${team}/views`);
    await page.getByRole("button", { name: "Board" }).click();
    const column = (name: string) => page.locator(".column").filter({ has: page.getByRole("heading", { name, exact: true }) });
    await expect(column("Not started")).toBeVisible();
    await say(page, "Forty tickets on a board. Now ten agents arrive at once, each a program of its own that works through MCP.");

    // Each takes whatever is ready next, does it, and merges it, until nothing is left.
    const claims: { ticket: string; epoch: number; who: string }[] = [];
    const planned = 40;
    let done = 0;
    const found = new Map([["Write the page of Matcha", "Say how to whisk matcha"], ["Write the page of Pu Erh", "Say how long an old tea keeps"]]);
    const work = async ({ name, agent }: (typeof swarm)[number], place: number) => {
      const own = pages.get(name) as Project;
      for (let turn = 0; done < planned + found.size; turn++) {
        const { ticket } = (await agent.use("tickets_claim_next", { team })) as { ticket?: Held };
        if (!ticket) {
          await new Promise((r) => setTimeout(r, 400));
          continue;
        }
        const { id, title, hold } = ticket;
        claims.push({ ticket: id, epoch: hold.epoch, who: name });
        // An agent thinks. They do not all take the same time.
        if (filming) await new Promise((r) => setTimeout(r, 2500 + 450 * ((place * 7 + turn * 3) % 10)));
        // What someone needs to know to begin, with the notes of whoever had it before.
        await agent.use("tickets_context", { ticket: id });
        const more = found.get(title);
        if (more) await agent.use("tickets_create", { team, title: more });
        const branch = `${name.toLowerCase()}-${id}`;
        own.git("fetch", "-q", "origin", "main");
        own.git("checkout", "-q", "-B", branch, "origin/main");
        const head = own.commit(title, { [`pages/${slug(title)}.md`]: `# ${title}\n\nWritten by ${name}.\n` });
        own.git("push", "-q", "origin", branch);
        const { pull } = await agent.use("pulls_create", { unsure: {}, repo, branch, title, description: "One of the pages of the plan.", closes: [id] });
        await agent.use("tickets_note", { ticket: id, epoch: hold.epoch, progress: "Written, and merged." });
        await agent.use("pulls_merge", { pull: pull.id, head });
        done++;
      }
    };
    const swarming = Promise.all(swarm.map(work));
    // A mistake shows at once, and not only when the film has gone on.
    let broke: unknown;
    swarming.catch((e) => {
      broke = e;
    });
    await expect(column("In progress").locator(".card").first()).toBeVisible();
    await say(page, "Each asks for the next ticket that is ready. Plumbline gives every ticket to only one of them.");
    await expect.poll(() => broke ?? done, { timeout: 60_000 }).toBeGreaterThan(9);
    await say(page, "When the first ten are done, the tickets that waited for them open up and are taken at once.");
    await quick(page, () => expect.poll(() => (broke ? String(broke) : done), { timeout: 200_000 }).toBe(planned + found.size));
    await swarming;
    await look(page);
    const tickets = await all(true);
    expect(tickets.length).toBe(42);
    await page.goto(`/${org}/tickets/${team}/closed`);
    await expect(page.getByText("Tell customers about the new pages").first()).toBeVisible();
    await say(page, "All done, plus two that the agents noticed on the way. Each one is a merged pull request.");
  } finally {
    // No machine is there for the checks of its forty pull requests. They would wait in front of those of
    // other journeys.
    for (let open = await waiting(); open.length > 0; open = await waiting()) for (const r of open) await boss.use("runs_cancel", { run: r.id });
    await says.stop();
  }
});
