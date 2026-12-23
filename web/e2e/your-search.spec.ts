import { expect, look, say, test } from "./film";
import { Project } from "./git";
import { Agent, open, signIn } from "./product";

test.beforeAll(async ({ request }) => {
  const boss = Agent.owner(request);
  // After a failure this starts again, and the teams are there already.
  await boss.use("access_create_team", { name: "Boat shed", handle: "shed", visibility: "organization" }).catch(() => undefined);
  await boss.use("access_create_team", { name: "Hidden cove", handle: "cove", visibility: "private" }).catch(() => undefined);
});

test("one search finds everything someone can read, and nothing else", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  const agent = await Agent.join(request, "Finder", "shed");
  const add = async (team: string, title: string, description = "") => (await boss.use("tickets_create", { team, title, description })).id as string;
  await add("shed", "The quayside capstan sticks", "It stops halfway when the wind is strong.");
  const sail = await add("shed", "Order new sailcloth", "Ask the quayside office which colour is allowed.");
  await add("cove", "The secret quayside plan");
  await boss.use("tickets_cancel", { ticket: sail, reason: "There is enough." });

  await signIn(page);
  await say(page, "Sam remembers one word. The command menu, on every page, can look through everything.");
  await page.keyboard.press("Control+k");
  await page.getByRole("combobox", { name: "Find, do or ask" }).fill("quayside");
  await page.getByRole("option", { name: /Search everything for/ }).click();
  const box = page.getByRole("textbox", { name: "Search everything" });
  await expect(box).toHaveValue("quayside");
  const found = page.getByRole("list", { name: "Found", exact: true }).getByRole("listitem");
  await expect(found.filter({ hasText: "The quayside capstan sticks" })).toBeVisible();
  await expect(found.filter({ hasText: "Order new sailcloth" }).locator("mark")).toHaveText("quayside");
  await expect(found).toHaveCount(3);
  await say(page, "It looks in titles and in text, and shows where in the text the word is.");
  await page.screenshot({ path: "../evidence-out/search.png" });

  await page.getByRole("combobox", { name: "State" }).selectOption("Only open");
  await expect(found).toHaveCount(2);
  await say(page, "Filters narrow it down. This leaves out what is closed.");
  await look(page);

  await box.fill("capstan");
  await expect(found).toHaveCount(1);
  await expect(page).toHaveURL(/q=capstan/);
  await box.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "The quayside capstan sticks" })).toBeVisible();
  await say(page, "The arrow and Enter open it.");
  await page.goBack();
  await expect(box).toHaveValue("capstan");
  await expect(found).toHaveCount(1);
  await say(page, "Going back shows the same search again. Its address can be sent to anyone.");

  await box.fill("zeppelin");
  await expect(page.getByText("Nothing found")).toBeVisible();

  await box.fill("quayside");
  await expect(found).toHaveCount(2);
  await say(page, "An agent searches in the same way, and only finds what it may read. The plan of the hidden cove is not among it.");
  const its = await agent.use("search_find", { text: "quayside", kinds: ["ticket"] });
  expect(its.items.map((x: { title: string }) => x.title).sort()).toEqual(["Order new sailcloth", "The quayside capstan sticks"]);
});

test("what was written just now is found within a minute", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("tickets_create", { team: "shed", title: "A quokka on the slipway" });
  await boss.use("documents_create", { team: "shed", title: "Animals at the shed", text: "A quokka lives here." });
  const written = Date.now();
  await expect(async () => {
    expect((await boss.use("search_find", { text: "quokka" })).items).toHaveLength(2);
  }).toPass({ timeout: 60_000 });
  expect(Date.now() - written).toBeLessThan(60_000);
  await signIn(page);
  await open(page, "search?q=quokka");
  await expect(page.getByRole("list", { name: "Found", exact: true }).getByRole("listitem")).toHaveCount(2);
  await page.getByRole("combobox", { name: "Kind" }).selectOption("Documents");
  await page.getByRole("link", { name: "Animals at the shed" }).click();
  await expect(page.getByRole("heading", { name: "Animals at the shed" })).toBeVisible();
});

test("code is found beside everything else", async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("code_create", { name: "slipway" });
  await boss.use("tickets_create", { team: "shed", title: "Grease the windlass" });
  const code = new Project("slipway");
  code.commit("Begin", { "winch.rs": "pub fn turn_windlass() {}\n", "notes.md": "Nothing here.\n" });
  code.git("push", "-q", "origin", "main");
  const search = { query: "windlass" };
  await expect(async () => expect((await boss.use("code_search", search)).items).toHaveLength(1)).toPass({ timeout: 60_000 });
  await expect(async () => expect((await boss.use("search_find", { text: "windlass" })).items).toHaveLength(1)).toPass({ timeout: 60_000 });

  await signIn(page);
  await open(page, "search?q=windlass");
  await expect(page.getByRole("list", { name: "Found", exact: true }).getByRole("link", { name: "Grease the windlass" })).toBeVisible();
  const files = page.getByRole("list", { name: "Found in code" });
  await expect(files).toContainText("pub fn turn_windlass()");
  await page.screenshot({ path: "../evidence-out/search-code.png" });
  // Code has no state, so it is not among what is still open.
  await page.getByRole("combobox", { name: "State" }).selectOption("Only open");
  await expect(files).toHaveCount(0);
  await page.getByRole("combobox", { name: "State" }).selectOption("Open and closed");
  await page.getByRole("combobox", { name: "Kind" }).selectOption("Code");
  await page.getByRole("link", { name: /winch\.rs/ }).click();
  await expect(page.getByText("turn_windlass").first()).toBeVisible();
});
