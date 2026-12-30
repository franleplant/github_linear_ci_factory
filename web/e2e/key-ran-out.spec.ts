import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { member } from "./person";
import { Agent, open } from "./product";
import { Service } from "./service";

test.use({ full: false });

const NAMES = ["Kiln watcher", "Glaze mixer", "Shelf stacker"];

test("a service whose key ran out holds up its agents until someone enters a new one", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  const NEW = "the-new-kiln-key";
  const sentry = new Service(() => ({ id: "12", title: "The kiln is too hot", culprit: "kiln/heat" }));
  sentry.status = (key) => (key.endsWith(NEW) ? 200 : 401);
  const mind = new Mind((turn, messages): Line => {
    const ticket = /ticket:([a-z0-9]+) was assigned to you/.exec(JSON.stringify(messages))?.[1] ?? "";
    const lines: Line[] = [
      { uses: [["use", { operation: "tickets.claim", input: { ticket } }]] },
      { uses: [["use", { operation: "@kiln-errors.get_issue", input: { organization: "pots", issue: "12" } }]] },
    ];
    return lines[turn] ?? { uses: [["finish", { outcome: "done", summary: JSON.stringify(messages).includes("The kiln is too hot") ? "The kiln is too hot." : "I could not read it." }]] };
  }, 10);
  let provider: { id: string } | undefined;
  try {
    await owner.use("access_create_team", { handle: "kiln-room", name: "Kiln room" });
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models for the kiln room", address: await mind.start(), models: [{ name: "kiln-large", context: 100_000, output: 4000 }] });
    await owner.use("connections_connect", { service: "sentry", id: "kiln-errors", name: "Kiln errors", key: "the-old-kiln-key", private: true, inside: true, address: await sentry.start() });
    const mara = await member(browser, "Mara Klee");
    await owner.use("access_give", { place: "connection:kiln-errors", to: { member: mara.id }, level: "manage" });
    const to = [];
    for (const name of NAMES) {
      const made = await owner.use("agents_save", { text: `name = "${name}"\nmodel = "kiln-large"\ninstructions = "Help."\ntools = ["tickets.*", "@kiln-errors.*"]\nmay = { write = ["team:kiln-room"], read = ["connection:kiln-errors"] }` });
      await owner.use("access_give", { place: "connection:kiln-errors", to: { member: made.agent.id }, level: "read" });
      to.push({ agent: made.agent.id, ticket: (await owner.use("tickets_create", { team: "kiln-room", title: `Look at error 12 for the ${name}`, unrelated: true })).id });
    }
    await page.context().addCookies(mara.cookies);
    await open(page, "home");
    await owner.use("tickets_give_out", { to });

    const line = page.getByRole("link", { name: /3 tasks wait: Kiln errors does not let agents in/ });
    await expect(line).toBeVisible({ timeout: 30_000 });
    await say(page, "Three agents need the same service, and its key ran out. Mara looks after the service and has one line.");
    await line.click();
    await look(page);
    await page.getByRole("button", { name: "Enter a new key" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("Key", { exact: true }).fill(NEW);
    await say(page, "She enters a new key right there.");
    await form.getByRole("button", { name: "Save" }).click();
    await expect(form).toBeHidden();

    const outcomes = async () => {
      const runs = (await owner.use("runs_list", { place: "team:kiln-room" })).items as { state: string }[];
      return runs.map((r) => r.state);
    };
    await expect.poll(outcomes, { timeout: 60_000 }).toEqual(["succeeded", "succeeded", "succeeded"]);
    // The bare number also comes up by chance in times and identifiers.
    expect(JSON.stringify(mind.heard)).not.toContain("answered 401");
    await open(page, "home");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await expect(line).toBeHidden();
    await say(page, "All three went on by themselves. Nobody had to give them their work again.");
    await open(page, "agents/connections/kiln-errors");
    await expect(page.getByText("Connected", { exact: true })).toBeVisible();
    await expect(page.getByText(/waits? for it/)).toHaveCount(0);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id });
    mind.stop();
    sentry.stop();
  }
});
