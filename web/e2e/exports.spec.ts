// Taking everything out (ADM-8), and what a person sees of it.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, say, test } from "./film";
import { Agent, goTo, signIn } from "./product";

test("an organization is exported, and other programs read it", { tag: "@film" }, async ({ page, request }) => {
  const boss = Agent.owner(request);
  await boss.use("access_create_team", { name: "Leaving", handle: "leaving" });
  await boss.use("tickets_create", { team: "leaving", title: "Pack the lighthouse" });
  await signIn(page);
  await goTo(page, "Exports");
  await say(page, "Everything in an organization can be taken out again.");
  await page.getByRole("button", { name: "New export" }).click();
  await say(page, "It has what you can see. Private conversations need a reason, and everyone is told.");
  await page.getByRole("dialog").getByRole("button", { name: /export/i }).last().click();
  const download = page.getByRole("link", { name: "Download" });
  await expect(download).toBeVisible({ timeout: 60_000 });
  await expect(page.getByRole("row", { name: /tickets/ })).toBeVisible();
  await say(page, "It is ready: one archive, with a folder for each kind of thing.");
  const [file] = await Promise.all([page.waitForEvent("download"), download.click()]);
  const folder = mkdtempSync(join(tmpdir(), "export-"));
  await file.saveAs(join(folder, "all.tar"));
  execFileSync("tar", ["-xf", "all.tar"], { cwd: folder });
  execFileSync("sha256sum", ["--check", "--quiet", "SHA256SUMS"], { cwd: folder });
  const found = execFileSync("grep", ["-rh", "Pack the lighthouse", "tickets"], { cwd: folder }).toString();
  expect(JSON.parse(found.split("\n")[0] ?? "")).toMatchObject({ title: "Pack the lighthouse" });
  expect(readFileSync(join(folder, "README.md"), "utf8")).toContain("tickets");
  await say(page, "Other programs read it: plain JSON, and repositories that Git can clone.");
});
