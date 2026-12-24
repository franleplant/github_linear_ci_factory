import { expect, test } from "./film";
import { furnish } from "./furnish";
import { Agent } from "./product";
import { crawl } from "./views";

test.use({ video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view is found by following links", async ({ page, request }) => {
  await crawl(page, await furnish(request));
});

// The server carries the TLA+ model and reads its own log. By now the scripts did to tickets what people and agents do.
test("the model of tickets allows everything that the scripts did", async ({ request }) => {
  let judged = -1;
  const ask = async () => (await Agent.owner(request).use("conformance_get", {})) as { allowed: number; not_allowed: number; too_large: number; items: object[] };
  await expect.poll(async () => judged === (judged = (await ask()).allowed), { intervals: [12_000], timeout: 120_000 }).toBe(true);
  const { allowed, not_allowed, too_large, items } = await ask();
  expect({ not_allowed, too_large, items }).toEqual({ not_allowed: 0, too_large: 0, items: [] });
  expect(allowed).toBeGreaterThan(50);
});
