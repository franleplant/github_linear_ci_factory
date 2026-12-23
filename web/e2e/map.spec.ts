// Finds every view once, after the scripts have left content in every area.
import { test } from "./film";
import { findViews } from "./views";

test.use({ video: "off", contextOptions: { reducedMotion: "reduce" } });

test("every view can be reached by following links", async ({ page }, info) => {
  test.setTimeout(180_000);
  const all = await findViews(page);
  const kinds = new Set(all.map((v) => v.kind));
  info.annotations.push({ type: "found", description: `${all.length} views of ${kinds.size} kinds` });
  console.log(`${all.length} views of ${kinds.size} kinds`);
});
