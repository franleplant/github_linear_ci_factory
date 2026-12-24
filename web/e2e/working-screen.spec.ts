import { expect, look, say, test } from "./film";
import { type Line, Mind } from "./mind";
import { Agent, open, signIn } from "./product";
import { Machine } from "./stand-in";

const filming = process.env.RECORD === "1";
/** The page that the agent works on, before and after it is right. */
const till = (total: string) => `<!doctype html><title>Order</title><style>
  body { font: 17px/1.5 system-ui; margin: 0; background: #f6f4ef; color: #222 } main { max-width: 420px; margin: 40px auto; background: #fff; padding: 28px; border-radius: 10px }
  li { display: flex; justify-content: space-between; border-bottom: 1px solid #ddd; padding: 8px 0 } ul { padding: 0 } b { float: right }</style>
  <main><h2>Your order</h2><ul><li>Teapot <span>32.00</span></li><li>Two cups <span>14.00</span></li></ul><p>Total <b>${total}</b></p></main>`;
const lines: Line[] = [
  { thought: "I look at the page before I change anything.", uses: [["browse", { steps: [{ do: "go", on: "localhost:3000/order" }] }]] },
  { thought: "The total leaves out the second line. I look for where it is added up.", uses: [["run", { command: "grep -rn total src" }]] },
  { thought: "Someone was here and changed the rounding. I look at the page again.", uses: [["browse", { steps: [{ do: "go", on: "localhost:3000/order" }, { do: "wait", on: "46.00" }], save: "evidence/after.jpg" }]] },
  { uses: [["finish", { outcome: "done", summary: "The total now counts every line. Sam had changed the rounding by hand, and I kept that." }]] },
];
const work = `name = "Mend the order page"
[[on]]
by_hand = true
[[steps]]
id = "mend"
name = "Mend the page"
machines = "screens"
[steps.agent]
agent = "Page mender"
task = "The total on the order page is wrong. Find out why and mend it."
`;

test("a person sees the page that an agent sees, takes over its machine, and hands it back", { tag: "@film" }, async ({ page, request, browser }) => {
  const mind = new Mind((turn) => lines[Math.min(turn, lines.length - 1)] as Line, filming ? 4000 : 200);
  const owner = Agent.owner(request);
  const aside = await browser.newPage({ viewport: { width: 900, height: 560 } });
  const seen = async (total: string) => {
    await aside.setContent(till(total));
    return { media: "image/jpeg", data: (await aside.screenshot({ type: "jpeg", quality: 80 })).toString("base64") };
  };
  let provider: { id: string } | undefined;
  try {
    const models = [{ name: "eyes-large", context: 100_000, output: 4000, sees: true, costs: { input: 1, output: 5 } }];
    provider = await owner.use("providers_connect", { kind: "compatible", name: "Models that see", address: await mind.start(), models });
    await owner.use("access_create_team", { handle: "orders", name: "Orders" });
    await owner.use("agents_save", { text: `name = "Page mender"\ninstructions = "Mend pages, and look at them before and after."\nhands = ["run", "browse"]\nmodel = "eyes-large"\n` });
    const machine = await Machine.attach(request, owner, "bench", "team:orders", "screens");
    const { id } = await owner.use("workflows_save", { place: "team:orders", text: work, on: true });
    const { id: run } = await owner.use("workflows_start", { workflow: id });
    const at = await machine.take();

    await signIn(page);
    await open(page, `agents/run/${run}`);
    const first = await machine.errand(at);
    expect(first.what.browse?.steps[0]?.on).toBe("localhost:3000/order");
    await machine.did(at, first.number, "Order\nhttp://localhost:3000/order\n\nYour order Teapot 32.00 Two cups 14.00 Total 32.00", await seen("32.00"));
    const screen = page.locator(".agents-screen");
    await expect(screen.getByRole("img", { name: "The page in its browser: Order" })).toBeVisible();
    await expect(screen).toContainText("localhost:3000/order");
    await say(page, "An agent mends a page. Its browser is shown here, so Sam sees what it sees: 32 and 14 do not make 32.");
    await page.screenshot({ path: "../evidence-out/agent-screen.png", fullPage: true });

    const second = await machine.errand(at);
    await say(page, "Sam knows this page and wants to look at something on the agent's machine.");
    await page.getByRole("button", { name: "Take over its machine" }).click();
    await expect(page.getByRole("dialog", { name: "Take over its machine" })).toContainText("not its secrets or its access");
    await look(page);
    await page.getByRole("dialog", { name: "Take over its machine" }).getByRole("button", { name: "Take over its machine" }).click();
    await expect(page).toHaveURL(/workflows\/preview\//);
    const prompt = "\u001b[32m/work\u001b[0m # ";
    await machine.terminal(at, prompt, (c) => (c.startsWith("sed") ? "" : "src/total.js:3: return round(lines[0].price)\r\n") + prompt);
    const terminal = page.getByRole("textbox", { name: /^Terminal/ });
    await terminal.pressSequentially("grep -rn round src", { delay: 40 });
    await terminal.press("Enter");
    await expect(page.getByText("src/total.js:3").first()).toBeVisible();
    await machine.did(at, second.number, "src/total.js:3: return round(lines[0].price)\n");
    await say(page, "This is the agent's own machine, with its files. The agent waits meanwhile.");
    await page.screenshot({ path: "../evidence-out/agent-machine-taken.png", fullPage: true });

    await open(page, `agents/run/${run}`);
    await expect(page.locator(".machine-taken")).toBeVisible();
    await say(page, "Its page says who has the machine. Sam hands it back.");
    await page.getByRole("button", { name: "Hand its machine back" }).click();
    await expect(page.locator(".machine-taken")).toHaveCount(0);

    const third = await machine.errand(at);
    await machine.did(at, third.number, "Order\nhttp://localhost:3000/order\n\nYour order Teapot 32.00 Two cups 14.00 Total 46.00", await seen("46.00"));
    await expect(page.getByText("The total now counts every line.").first()).toBeVisible();
    await say(page, "It was told that someone had been there, looked again, and finished. Who took over stays on record.");
    await page.screenshot({ path: "../evidence-out/agent-screen-after.png", fullPage: true });
    await look(page);
  } finally {
    if (provider) await owner.use("providers_disconnect", { provider: provider.id }).catch(() => undefined);
    await aside.close();
    mind.stop();
  }
});
