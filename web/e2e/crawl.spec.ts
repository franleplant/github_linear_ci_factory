import { test } from "./film";
import { crawl } from "./views";

test.use({ video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view is found by following links", async ({ page }) => {
  await crawl(page);
});
