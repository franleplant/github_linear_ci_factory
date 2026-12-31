// One of what the other scripts may leave nothing of, so that no kind of page is missing when every
// page is looked at. It is all in a team of its own.
import type { APIRequestContext } from "@playwright/test";
import { expect } from "./film";
import { Code } from "./machine";
import { Mind } from "./mind";
import { Agent } from "./product";

const TEAM = "skerry";

/** Gives back the pages that one gets to in another way than through a link, such as by pressing a button. */
export async function furnish(request: APIRequestContext): Promise<string[]> {
  const boss = Agent.owner(request);
  // A script that ran out of time leaves its stand-in model connected. Then agents need a model that is there.
  for (const left of (await boss.use("providers_list", {})).items) await boss.use("providers_disconnect", { provider: left.id });
  await boss.use("access_create_team", { name: "Skerry", handle: TEAM, visibility: "organization" });
  await boss.use("teams_set_workflow", { team: TEAM, cycles: { first_day: "2026-01-05", weeks: 2, capacity: 20 }, intake: { introduction: "Tell us what is dark.", form: true } });
  const project = await boss.use("projects_create", { name: "Light the coast", teams: [TEAM], goal: "Every ship sees the shore" });
  const ticket = await boss.use("tickets_create", { team: TEAM, title: "Polish the lens", project: project.id });
  await boss.use("directions_propose", { project: project.id, kind: "new_goal", goal: "Every ship sees the harbour", why: "Few ships pass the shore." });
  await boss.use("views_save", { name: "Lamps", look: { teams: [TEAM] }, share_with: TEAM });
  await boss.use("templates_save", { team: TEAM, name: "A new lamp", changes: [{ create: { title: "Buy oil" } }] });
  await boss.use("recurring_save", { team: TEAM, title: "Wind the clockwork", rhythm: { days: 3 } });
  await boss.use("proposals_ask", { team: TEAM, goal: "Paint the tower" });

  // Nothing answers there, so there is something that did not arrive.
  const address = await boss.use("outgoing_create", { name: "Harbour office", url: "https://harbour.example/bell", place: `team:${TEAM}` });
  await boss.use("outgoing_try", { address: address.id });

  const issues = `{"id":"bd-1","title":"Trim the wick","status":"open","priority":1,"issue_type":"task","created_by":"ada","created_at":"2026-01-02T03:04:05Z"}\n`;
  const file = await boss.upload("issues.jsonl", Buffer.from(issues));
  await boss.use("imports_start", { from: "beads", team: TEAM, file });

  await boss.use("agents_save", { text: `name = "Keeper of the lamp"\nabout = "Watches the lamp"\nmodel = "none"\ninstructions = "Watch."\nmay = { write = ["team:${TEAM}"] }\nlimits = { dollars = 1 }\n` });
  // Three that do the same, with long names, which the list of agents says beside each.
  for (const side of ["northern", "southern", "western"])
    await boss.use("agents_save", { text: `name = "Watcher of the ${side} breakwater"\nabout = "Watches the breakwater"\nmodel = "none"\ninstructions = "Look at the breakwater after each storm. Say which stones moved, how far they moved, and who has to know."\nmay = { write = ["team:${TEAM}"] }\nlimits = { dollars = 1 }\n` });
  await boss.use("tickets_claim", { ticket: ticket.id });
  await boss.use("moves_send", {
    agent: "Keeper of the lamp",
    place: `team:${TEAM}`,
    work: { next: "Go on with the other side.", ticket: ticket.id, plan: [{ text: "One side", done: true }, { text: "The other side" }], conversation: [{ by: "person", text: "Polish both sides." }] },
  });

  // Two changes to the same line, of which one is in already.
  const code = await Code.create(boss, `${TEAM}-code`, { "lamp.sh": "echo dark\n" });
  code.push("bright", { "lamp.sh": "echo bright\n" }, "Light it");
  code.push("red", { "lamp.sh": "echo red\n" }, "Light it in red");
  const open = async (branch: string) => (await boss.use("pulls_create", { unsure: {}, repo: code.id, branch, title: `Let the lamp be ${branch}`, description: "Ships want to see it." })).pull;
  const first = await open("bright");
  const second = await open("red");
  await boss.use("pulls_merge", { pull: first.id, head: first.head });

  // Small changes that wait for Sam, as many as it takes to be read together.
  const writer = await Agent.at(request, "Keeper of the logbook", `repo:${code.id}`);
  const { id: sam } = await boss.use("access_me", {});
  for (const page of ["fog", "oil", "wind", "storms"]) {
    // Two of them change the same file.
    const also = page === "storms" ? { "docs/fog.md": "Storms take the fog away.\n" } : {};
    code.push(`note-${page}`, { [`docs/${page}.md`]: `What we know about ${page}.\n`, ...also }, `Write about ${page}`, "origin/main", { token: writer.token, email: "logbook@example.com" });
    const { pull } = await writer.use("pulls_create", { unsure: {}, repo: code.id, branch: `note-${page}`, title: `Write down what we know about ${page}`, description: "Asked for." });
    await writer.use("pulls_ask_review", { pull: pull.id, who: [{ member: sam }] });
  }

  const fact = await boss.use("memory_save", { place: `team:${TEAM}`, text: "The oil comes by boat on Mondays." });
  // Everyone can ask about this repository, which another script made.
  await boss.use("questions_ask", { repo: "kite", title: "How long is the string?", text: "It is for the lighthouse." });

  // A model that does half of what it is asked, so that there is something to improve.
  const mind = new Mind(() => ({ uses: [["finish", { outcome: "partly", summary: "The oil is gone.", not_done: ["The lamp"] }]] }));
  const provider = await boss.use("providers_connect", { kind: "compatible", name: "Models for the skerry", address: await mind.start(), uses: ["agents", "drafts", "suggestions"], models: [{ name: "lamp-large", context: 1_000_000, output: 4000, costs: { input: 3, output: 15 } }] });
  try {
    const text = `name = "Lamplighter"\nabout = "Lights the lamp"\nmodel = "lamp-large"\ninstructions = "Light it."\nmay = { write = ["team:${TEAM}"] }\nlimits = { dollars = 1 }\n`;
    const { agent } = await boss.use("agents_save", { text });
    await boss.use("agents_save", { agent: agent.id, text: text.replace("Light it.", "Light it at dusk.") });
    const run = await boss.use("agents_assign", { agent: agent.id, task: "Light the lamp", place: `team:${TEAM}` });
    await expect.poll(async () => (await boss.use("runs_list", { place: `team:${TEAM}`, open: true })).items.length, { timeout: 60_000 }).toBe(0);
    await boss.use("corrections_propose", { about: `run:${run.id}`, text: "Fill the lamp first." });
    const improved = await boss.use("agents_improve", { agent: agent.id });
    // Few agents have versions that were compared, and only some agents are looked at.
    const compared = await boss.use("agents_compare", { agent: agent.id, first: 1, second: 2, tasks: [run.id] });
    await expect.poll(async () => (await boss.use("agents_comparison", { comparison: compared.id })).open, { timeout: 60_000 }).toBe(0);
    const wish = await boss.use("search_suggest", { words: "Buy oil for the lamp" });
    const steered = await boss.use("fleet_steer", { of: `team:${TEAM}`, kind: "pause", why: "There is fog" });
    const again = await boss.use("outgoing_repeat_failed", { address: address.id });
    const trouble = (await boss.use("trouble_list", { ended: true })).items[0];
    return [
      `agents/a/${agent.id}/edit`,
      `agents/improve/${improved.id}`,
      `agents/steering/${steered.steering.id}`,
      `agents/trouble/${trouble.id}`,
      `search/do/${wish.id}`,
      `activity/work/${again.id}`,
      `pulls/${second.id}/conflicts`,
      // These are for something that a link gives them, and stand alone too.
      "code/~search?q=lamp",
      "workflows/origin",
      `workflows/convert?in=repo:${code.id}`,
      `tickets/fact/${fact.id}`,
      // A comparison is found from here.
      `agents/a/${agent.id}`,
      // The list of cycles opens with one team, and that one may not work in cycles.
      `plans/cycles/${TEAM}`,
      // Only some repositories are looked at, because most are alike. Of these two, other scripts left what
      // the rest do not have: questions from outside, and an advisory.
      "code/kite",
      "code/signalbox",
    ];
  } finally {
    await boss.use("providers_disconnect", { provider: provider.id });
    mind.stop();
  }
}
