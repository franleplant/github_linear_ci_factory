// The first step of the demo with a real model instead of prepared answers. Only runs with a key in
// MODEL_KEY, and costs what the model takes for it, up to the budget that the demo sets: 10 dollars.
import { execFileSync } from "node:child_process";
import { resolve } from "node:path";
import { test } from "../film";
import { Agent, org } from "../product";
import { Runner } from "./workshop";

test("a real model turns a bug report into a tested pull request", async ({ request }) => {
  test.skip(!process.env.MODEL_KEY, "MODEL_KEY is not set");
  test.setTimeout(30 * 60_000);
  const boss = Agent.owner(request);
  const demo = (...args: string[]) =>
    execFileSync("python3", ["scripts/demo.py", ...args, "--url", process.env.E2E_URL ?? "", "--org", org, "--token", boss.token], { cwd: resolve(import.meta.dirname, "../../.."), encoding: "utf8" });
  const real = process.env.MODEL_ADDRESS ? ["--address", process.env.MODEL_ADDRESS, "--model", process.env.MODEL_NAME ?? ""] : [];
  demo("fill", ...real);
  const runner = await Runner.start(boss, "org");
  try {
    console.log(demo("check", "--minutes", "25"));
  } finally {
    runner.stop();
  }
});
