// Keeping what a case needs, although it is deleted (ADM-14).
import { expect, say, test } from "./film";
import { goTo, org, signIn } from "./product";
import { member } from "./person";

test("an owner keeps what someone wrote, and ends it when the case is over", { tag: "@film" }, async ({ page, browser }) => {
  const nora = await member(browser, "Nora Keeps");
  const hers = await browser.newContext({ baseURL: process.env.E2E_URL ?? "" });
  await hers.addCookies(nora.cookies);
  const ask = async (op: string, data: object) => {
    const r = await hers.request.post(`/api/v1/${org}/${op}`, { data });
    expect(r.ok(), await r.text()).toBe(true);
    return (await r.json()).output;
  };
  const { id: channel } = await ask("chat.create_channel", { name: "harbor-papers" });

  await signIn(page);
  await goTo(page, "Legal holds");
  await expect(page.getByText("There is no legal hold")).toBeVisible();
  await say(page, "Sometimes a legal case needs what people wrote, even if they delete it.");
  await page.getByRole("button", { name: "Begin legal hold" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Who").selectOption({ label: "Nora Keeps" });
  await dialog.getByLabel("Why").fill("Case 12, the harbor contract");
  await say(page, "An owner says whom it is on, and why. Nobody else is told.");
  await dialog.getByRole("button", { name: "Begin legal hold" }).click();
  const holds = page.getByRole("list", { name: "Legal holds" });
  await expect(holds).toContainText("Nora Keeps");

  const { message: { id: message } } = await ask("chat.post", { conversation: `channel:${channel}`, text: "The contract was changed on Friday" });
  await ask("chat.delete", { message });
  const seen = await ask("chat.read", { conversation: `channel:${channel}` });
  expect(JSON.stringify(seen)).not.toContain("changed on Friday");
  const refused = await hers.request.post(`/api/v1/${org}/holds.list`, { data: {} });
  expect(refused.ok()).toBe(false);
  await page.reload();
  await expect(holds).not.toContainText("Versions kept so far: 0");
  await say(page, "Nora wrote something and deleted it. To everyone it is gone, and the hold kept it.");

  await holds.getByRole("button", { name: "Still needed" }).click();
  await dialog.getByLabel("Why is it still needed?").fill("The hearing is in March");
  await dialog.getByRole("button", { name: "Still needed" }).click();
  await expect(holds).toContainText("Confirmed by");
  await say(page, "Owners are asked again from time to time. Until they answer, it stays.");

  await holds.getByRole("button", { name: "End" }).click();
  await dialog.getByLabel("Why is it not needed any more?").fill("The case is closed");
  await dialog.getByRole("button", { name: "End" }).click();
  await expect(holds).toContainText("Ended by");
  await say(page, "Once it ends, what it kept is erased. That there was a hold stays on record.");
});
