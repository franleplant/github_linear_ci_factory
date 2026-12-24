import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const filming = process.env.RECORD === "1";

/** The number that a source with this title has in what the model was given. */
const numberOf = (given: string, title: string) => Number(new RegExp(`number="(\\d+)"[^>]*>\\n${title}`).exec(given)?.[1]);

/** A stand-in for a model. It searches first, and says only what is in what it was given. */
const answer = (given: string): Line => {
  if (given.includes("Nothing was searched for yet.")) return { uses: [["search", { searches: given.includes("ferry") ? ["ferry"] : ["parrot"] }]] };
  if (given.includes("parrot") || !given.includes("The ferry leaves late")) return { uses: [["answer", { statements: [] }]] };
  const late = numberOf(given, "The ferry leaves late");
  const plan = numberOf(given, "How the ferry runs");
  const statements = [
    { text: "The ferry waits for the last bus, which comes ten minutes after it should leave.", sources: [late, plan] },
    { text: "Leaving at 8:20 instead is proposed.", sources: [late] },
    { text: "Ferries are often late everywhere.", sources: [] },
  ];
  return { uses: [["answer", { statements }]] };
};

test("a question is answered from what someone can read, with its sources, or not at all", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind((_, messages) => answer(messages.map((m) => m.content).join("\n")), filming ? 3000 : 200);
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Ferry", handle: "ferry", visibility: "organization" }).catch(() => undefined);
  const models = [{ name: "reader-large", context: 200_000, output: 16_000, costs: { input: 1, output: 5 } }];
  const connected = await boss.use("providers_connect", { kind: "compatible", name: "Reading room", address: await mind.start(), key: "a-key-that-is-sealed", uses: ["agents", "answers"], models });
  try {
    await boss.use("tickets_create", { team: "ferry", title: "The ferry leaves late", description: "It waits for the last bus. Leave at 8:20 instead." });
    await boss.use("documents_create", { team: "ferry", title: "How the ferry runs", text: "The last bus arrives at 8:20. The ferry should leave at 8:10." });

    await signIn(page);
    await open(page, "search");
    await say(page, "Sam wants to know something, and does not know where it is written.");
    await page.getByRole("textbox", { name: "Search everything" }).fill("Why is the ferry late?");
    await page.getByRole("button", { name: "Ask this as a question" }).click();
    await say(page, "A model looks for it, only in what Sam can read.");
    await expect(page.locator(".answer")).toContainText("waits for the last bus");
    await expect(page.locator(".answer")).toContainText("Leaving at 8:20 instead is proposed.");
    await say(page, "Each statement has the numbers of the sources it rests on.");
    // It said one thing without a source.
    await expect(page.locator(".answer")).not.toContainText("everywhere");
    await expect(page.locator(".answer p")).toHaveCount(2);
    const sources = page.locator(".answer-sources li");
    await expect(sources).toHaveCount(2);
    await look(page);
    await page.screenshot({ path: "../evidence-out/answer.png" });
    await say(page, "The model also said something that no source says. Plumbline left that out.");
    await sources.getByRole("link", { name: /The ferry leaves late/ }).click();
    await expect(page.getByRole("heading", { name: "The ferry leaves late" })).toBeVisible();
    await say(page, "A source is one click away.");

    await say(page, "The next question comes up while reading. The box to find things takes it too.");
    await page.keyboard.press("ControlOrMeta+k");
    const box = page.getByRole("combobox", { name: "Find, do or ask" });
    await box.fill("parrot");
    await expect(page.getByRole("option", { name: /^Search everything/ })).toBeVisible();
    // One word is looked for, and is no question.
    await expect(page.getByRole("option", { name: /^Ask/ })).toHaveCount(0);
    await box.fill("Who feeds the parrot?");
    await expect(page.getByRole("option", { name: /^Ask/ })).toHaveAttribute("aria-selected", "true");
    await page.screenshot({ path: "../evidence-out/ask-box.png" });
    await box.press("Enter");
    // The question was asked on the page of a ticket, so that is what it is about.
    await expect(page.getByText("Asked about")).toContainText("The ferry leaves late");
    await expect(page.getByText("What you can read does not answer this")).toBeVisible();
    await say(page, "When nothing Sam can read has the answer, it says so and guesses nothing.");
    await page.screenshot({ path: "../evidence-out/answer-none.png" });
  } finally {
    await boss.use("providers_disconnect", { provider: connected.id });
    mind.stop();
  }
});
