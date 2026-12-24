import { expect, look, say, test } from "./film";
import { Mind } from "./mind";
import { Agent, open, signIn } from "./product";

const image = `registry.example.com/almanac/claude-code@sha256:${"4f".repeat(32)}`;

test("a person adds an agent program by its exact contents, and an agent is set to work with it", { tag: "@film" }, async ({ page, request }) => {
  const mind = new Mind(() => ({ uses: [] }), 200);
  const address = await mind.start();
  try {
    await signIn(page);
    await open(page, "agents/models");
    await page.getByRole("button", { name: /^Connect another/ }).click();
    await page.getByLabel("What to call it").fill("Models for programs");
    await page.getByLabel("Address").fill(address);
    await page.getByLabel("API key").fill("a-key-that-is-sealed");
    await page.getByLabel("Model, as the service calls it").fill("coder-large");
    await page.getByRole("button", { name: "Connect", exact: true }).click();
    await expect(page.getByRole("region", { name: "Models for programs" })).toBeVisible();

    const programs = page.getByRole("region", { name: "Agent programs", exact: true });
    await programs.scrollIntoViewIfNeeded();
    await say(page, "Agents work with a program that is built in. An organization can bring its own, such as Claude Code.");
    await programs.getByRole("button", { name: "Add a program" }).click();
    const form = page.getByRole("dialog");
    await form.getByLabel("Container image, by its exact contents").fill("registry.example.com/almanac/claude-code:latest");
    await form.getByRole("button", { name: "Add", exact: true }).click();
    await expect(form.getByRole("alert")).toBeVisible();
    await say(page, "A name such as latest can mean something else tomorrow, so it is refused.");
    await form.getByLabel("How it talks with its model").selectOption("compatible");
    await form.getByLabel("Container image, by its exact contents").fill(image);
    await form.getByRole("button", { name: "Add", exact: true }).click();
    await expect(form).toHaveCount(0);
    await expect(programs.getByRole("row").filter({ hasText: "claude-code" })).toContainText("Sam");
    await say(page, "This is the exact version, and who chose it.");
    await page.screenshot({ path: "../evidence-out/agent-programs.png", fullPage: true });

    await open(page, "agents/new");
    await page.getByLabel("Name", { exact: true }).fill("Coder with a program");
    await page.getByLabel("Instructions").fill("Make the change that the ticket asks for, and no other.");
    const choose = page.getByLabel("Program that does the work");
    await expect(choose).toHaveCount(0);
    for (const hand of ["Read and search files", "Change files, and push them where it may change code", "Run commands"]) await page.getByRole("checkbox", { name: hand }).check();
    await choose.selectOption("claude-code");
    await page.getByLabel("Model", { exact: true }).selectOption({ label: "coder-large (Models for programs)" });
    await say(page, "An agent with a machine can work with it. It still asks its model through Plumbline, so its limits and its record stay the same.");
    await page.getByRole("button", { name: "Create agent" }).click();
    await expect(page.getByRole("heading", { name: "Coder with a program" })).toBeVisible();
    await page.getByRole("button", { name: "Edit agent" }).click();
    await expect(choose).toHaveValue("claude-code");
    await look(page);
  } finally {
    const owner = Agent.owner(request);
    const all = (await owner.use("providers_list", {})).items as { id: string; name: string }[];
    for (const p of all.filter((p) => p.name === "Models for programs")) await owner.use("providers_disconnect", { provider: p.id });
    mind.stop();
  }
});
