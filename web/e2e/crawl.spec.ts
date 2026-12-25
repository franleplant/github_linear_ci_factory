import { expect, test } from "./film";
import { furnish } from "./furnish";
import { Agent } from "./product";
import { crawl } from "./views";

test.use({ video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view is found by following links", async ({ page, request }) => {
  await crawl(page, await furnish(request));
});

// The server carries the TLA+ models and reads its own log. By now the scripts did what people and agents do.
test("the models allow everything that the scripts did", async ({ request }) => {
  let judged = "";
  const ask = async () => (await Agent.owner(request).use("conformance_get", {})) as { models: { model: string; allowed: number; not_allowed: number; too_large: number }[]; items: object[] };
  await expect.poll(async () => judged === (judged = JSON.stringify((await ask()).models.map((m) => m.allowed))), { intervals: [12_000], timeout: 120_000 }).toBe(true);
  const { models, items } = await ask();
  expect(items).toEqual([]);
  expect(models.map((m) => [m.not_allowed, m.too_large])).toEqual(models.map(() => [0, 0]));
  expect(models.map((m) => [m.model, m.allowed > 5])).toEqual([["Tickets", true], ["MergeQueue", true], ["Workflows", true]]);
});
