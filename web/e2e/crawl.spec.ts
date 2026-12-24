import { test } from "./film";
import { furnish } from "./furnish";
import { crawl } from "./views";

test.use({ video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view is found by following links", async ({ page, request }) => {
  await crawl(page, await furnish(request));
});
