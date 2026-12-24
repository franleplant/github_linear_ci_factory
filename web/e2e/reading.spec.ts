// Finding one's way in a large change, and among things that are called the same.
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test("files of one name are told apart, and things of one name are one line when they are found", async ({ page, request }) => {
  const owner = Agent.owner(request);
  await owner.use("access_create_team", { handle: "atrium", name: "Atrium" });
  const repo = await owner.use("code_create", { name: "atrium" });
  const base = await owner.use("code_edit", { repo: repo.id, message: "Begin", changes: [{ do: "add", path: "README.md", text: "Atrium\n" }] });
  const lines = Array.from({ length: 200 }, (_, i) => `export const step${i} = ${i};`).join("\n");
  await owner.use("code_edit", {
    repo: repo.id,
    branch: base.branch,
    from: base.commit,
    new_branch: "two-indexes",
    message: "Add two indexes",
    changes: ["gate/index.ts", "hall/index.ts", "hall/lamp.ts"].map((path) => ({ do: "add", path, text: `${lines}\n` })),
  });
  const { pull } = await owner.use("pulls_create", { repo: repo.id, branch: "two-indexes", title: "Add two indexes", description: "Two places need the same steps." });
  for (const _ of [1, 2, 3]) await owner.use("tickets_create", { team: "atrium", title: "Quartz lamps flicker in the atrium" });

  await signIn(page);
  await open(page, `pulls/${pull.id}/code`);
  const files = page.getByRole("navigation", { name: "Changed files" });
  await expect(files.getByRole("link", { name: /^index\.ts\s*gate\// })).toBeVisible();
  await expect(files.getByRole("link", { name: /^index\.ts\s*hall\// })).toBeVisible();
  await expect(files.getByRole("link", { name: /^lamp\.ts/ })).not.toContainText("hall/");
  // Deep in a long file, its name is still there.
  await page.mouse.move(800, 500);
  await page.mouse.wheel(0, 2000);
  await expect(page.locator(".change > summary").filter({ hasText: "gate/index.ts" })).toBeInViewport();
  await page.screenshot({ path: "../evidence-out/reading-files.png" });

  await open(page, "search?q=quartz");
  const found = page.getByRole("list", { name: "Found" });
  await expect(found.getByRole("link", { name: "Quartz lamps flicker in the atrium" })).toHaveCount(1, { timeout: 60_000 });
  await found.getByRole("button", { name: "2 more of the same name" }).click();
  await expect(found.getByRole("link", { name: "Quartz lamps flicker in the atrium" })).toHaveCount(3);
});
