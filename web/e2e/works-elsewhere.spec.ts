import { expect, look, say, test } from "./film";
import { member } from "./person";
import { Agent, open, org } from "./product";

test.use({ full: false });

test("a person steers an agent that works elsewhere", { tag: "@film" }, async ({ page, request, browser }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "bakery-van", name: "Bakery van" });
  const tilda = await member(browser, "Tilda Roos");
  await owner.use("access_give", { place: "team:bakery-van", to: { member: tilda.id }, level: "write" });
  const packer = await Agent.join(request, "Van packer", "bakery-van", "Packs the van");
  await owner.use("access_set_sponsor", { agent: packer.id, sponsor: { member: tilda.id } });
  const ticket = (await owner.use("tickets_create", { team: "bakery-van", title: "Pack the van for Saturday", unrelated: true })).id as string;
  await page.context().addCookies(tilda.cookies);
  const tildas = async (operation: string, data: object) => {
    const did = await page.request.post(`/api/v1/${org}/${operation}`, { data });
    expect(did.ok(), await did.text()).toBe(true);
    return (await did.json()).output;
  };
  type Told = { items: { about: string; what: string; name?: string; answers_for_you?: boolean }[] };
  // Whatever it asks for, the answer has what came for it.
  const hears = async (about: string): Promise<Told["items"][number]> => {
    let found: Told["items"][number] | undefined;
    await expect.poll(async () => {
      const told = (await packer.use("access_me", {}))["_new_for_you"] as Told | undefined;
      found = told?.items.find((x) => x.about.startsWith(about)) ?? found;
      return found !== undefined;
    }, { timeout: 20_000 }).toBe(true);
    return found!;
  };

  await tildas("tickets.give", { ticket, agent: packer.id });
  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByText("Its program has to take it.")).toBeVisible();
  await say(page, "Van packer runs in a program of its own. Plumbline tells it that it has the ticket, and says that it cannot see more.");
  await look(page);
  expect(await hears(`ticket:${ticket}`)).toMatchObject({ what: "This ticket was assigned to you.", answers_for_you: true });

  const direct = await tildas("chat.open_direct", { members: [packer.id] });
  await tildas("chat.post", { conversation: `channel:${direct.id}`, text: "Leave out the bread for the market." });
  const wrote = await hears("channel:");
  expect(wrote).toMatchObject({ what: "Someone wrote to you.", name: "Tilda Roos" });
  expect(JSON.stringify(wrote)).not.toContain("bread");

  const epoch = (await packer.use("tickets_claim", { ticket })).hold.epoch as number;
  await packer.use("tickets_note", { ticket, epoch, progress: "The boxes are ready.", findings: "The van is in repair until Friday." });
  await packer.use("tickets_release", { ticket, epoch });

  // The ticket says why beside who it was, once, and offers to go on.
  await open(page, `tickets/t/${ticket}`);
  await expect(page.getByText("The agent stopped before this was finished")).toBeVisible();
  await expect(page.getByRole("button", { name: "Give it again" })).toBeVisible();
  await open(page, "home");
  await page.getByRole("link", { name: "Pack the van for Saturday" }).first().click();
  await expect(page.getByText("Van packer stopped before this was finished.")).toBeVisible();
  await expect(page.getByText("The van is in repair until Friday.")).toBeVisible();
  await say(page, "The agent gave the ticket back. Tilda sees that at once, with the reason, and says what is different when giving it again.");
  await look(page);
  await page.getByRole("textbox", { name: "What is different now" }).fill("Take the small car until Friday.");
  await page.getByRole("button", { name: "Give it again" }).click();
  await expect.poll(async () => (await owner.use("tickets_get", { ticket })).ticket.assignee).toBe(packer.id);
  expect(await hears(`ticket:${ticket}`)).toMatchObject({ what: "This ticket was assigned to you." });
  expect(JSON.stringify(await packer.use("tickets_context", { ticket }))).toContain("Take the small car until Friday.");
});
