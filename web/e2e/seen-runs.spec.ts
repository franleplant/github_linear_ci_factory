import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, look, say, test } from "./film";
import { Code, Machine } from "./machine";
import { Agent, asSam, open, signIn } from "./product";

const grind = `
name = "Grind"
on = [{ by_hand = true }]
[[steps]]
id = "grind"
run = "sh grind.sh"
check = "grind"
keep = [{ path = "results.xml", format = "junit" }]
`;
const echo = `
name = "Echo"
on = [{ by_hand = true }, { event = "run.finished" }]
[[steps]]
id = "say"
run = "true"
`;

test("evidence is made again with one press, workflows that start each other are stopped, and the page of costs adds it up", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  // The stones pass once, and then no more, as a test does that depends on something outside.
  const worn = join(tmpdir(), `worn-${Date.now()}`);
  const code = await Code.create(boss, "mill", {
    "grind.sh": `if [ -e ${worn} ]; then
  echo '<testsuite name="mill"><testcase name="the flour is fine"><failure message="It is coarse"/></testcase></testsuite>' > results.xml
  exit 1
fi
touch ${worn}
echo '<testsuite name="mill"><testcase name="the flour is fine"/></testsuite>' > results.xml
`,
  });
  const machine = await Machine.attach(boss, code);
  const make = async (text: string) => {
    const { id } = await boss.use("workflows_save", { place: `repo:${code.id}`, text });
    await asSam(request, "workflows_turn_on", { workflow: id });
    return id as string;
  };
  const first = await make(grind);
  const { id: run } = await boss.use("workflows_start", { workflow: first });
  await machine.work();

  await signIn(page);
  await open(page, `workflows/run/${run}`);
  await page.getByRole("list", { name: "What its tools said" }).getByRole("link", { name: "JUnit" }).click();
  await page.getByRole("link", { name: /the flour is fine/ }).click();
  await expect(page.getByRole("heading", { name: "Making it again" })).toBeVisible();
  await say(page, "The mill passed its test. This page has the command and the commit, so anyone can do the same elsewhere.");
  await page.getByRole("button", { name: "Make evidence again" }).click();
  await machine.work();
  const times = page.getByRole("list", { name: "Every time it ran on this version" }).getByRole("listitem");
  await expect(times).toHaveCount(2);
  await say(page, "Sam lets the machine do it again, on the same code. This time it fails. Both results are here, and it no longer counts as shown.");
  await page.screenshot({ path: "../evidence-out/seen-runs-again.png", fullPage: true });

  // It starts whenever a run ends, and so also when its own does.
  const second = await make(echo);
  await boss.use("workflows_start", { workflow: second });
  for (let n = 0; n < 9; n++) await machine.work();
  const runs = (await boss.use("runs_list", { workflow: second })).items as { id: string }[];
  expect(runs).toHaveLength(9);
  await open(page, `workflows/w/${second}/events`);
  await expect(page.getByText(/this looks like a loop/)).toBeVisible();
  await say(page, "Someone wrote a workflow that starts when a run ends, so it starts itself. After nine, Plumbline does not start another, and says why.");
  await page.getByRole("link", { name: "Show the whole chain" }).click();
  const led = page.getByRole("navigation", { name: "What led here" });
  await expect(led.getByRole("listitem")).toHaveCount(9);
  await say(page, "This is the last of them, with every run that led to it.");
  await page.screenshot({ path: "../evidence-out/seen-runs-loop.png", fullPage: true });

  await open(page, `workflows/usage?in=repo:${code.id}`);
  const row = page.getByRole("row", { name: /Echo/ });
  await expect(row).toContainText("9");
  await say(page, "What runs cost, how long they worked and waited, and how many succeeded is added up by workflow and by place.");
  await look(page);
  await page.screenshot({ path: "../evidence-out/seen-runs-usage.png", fullPage: true });
});
