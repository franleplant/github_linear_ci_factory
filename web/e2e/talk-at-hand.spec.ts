import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

test("whoever comes from another chat writes, answers and makes a ticket without a click too many", async ({ page, request }) => {
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Orchard", handle: "orchard", visibility: "organization" }).catch(() => undefined);
  const me = (await sam.use("access_me", {})).id;
  const pip = await Agent.join(request, "Pip", "orchard");
  const { id: channel } = await sam.use("chat_create_channel", { name: "orchard-talk", members: [pip.id] });
  const at = `channel:${channel}`;
  await pip.use("chat_post", { conversation: at, text: `@member:${me} the pear press leaks at the lid.` });
  const { id: direct } = await pip.use("chat_open_direct", { members: [me] });
  await pip.use("chat_post", { conversation: `channel:${direct}`, text: "Can you send me the list of pears?" });

  await signIn(page);
  await open(page, "chat/unread");
  const piles = page.locator(".pile h2");
  const [own, named] = [piles.filter({ hasText: "Pip" }), piles.filter({ hasText: "#orchard-talk" })];
  await expect(named).toBeVisible();
  // What was written to Sam alone is above what is in a channel.
  const top = async (x: typeof own) => (await x.boundingBox())?.y ?? 0;
  expect(await top(own)).toBeLessThan(await top(named));
  const leak = page.locator(".excerpt", { hasText: "leaks at the lid" });
  await expect(leak.getByText("For you")).toBeVisible();
  await expect(page.locator(".chat-line", { hasText: "orchard-talk" }).locator(".chat-badge")).toHaveText("1");
  await leak.getByRole("link", { name: "Reply" }).click();
  await expect(page.getByLabel("Thread", { exact: true }).getByRole("textbox", { name: "Reply" })).toBeFocused();
  await page.keyboard.type("I look at it now.");
  await page.keyboard.press("Enter");
  await expect(page.getByLabel("Thread", { exact: true }).getByText("I look at it now.")).toBeVisible();

  // A conversation that opens can be written in, also after a file was chosen.
  await page.locator(".chat-line", { hasText: "Pip" }).getByRole("link").click();
  const box = page.getByRole("textbox", { name: /^Write to/ });
  await expect(box).toBeFocused();
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Attach files" }).click();
  await (await chooser).setFiles({ name: "pears.csv", mimeType: "text/csv", buffer: Buffer.from("Conference;12\n") });
  await expect(box).toBeFocused();
  await expect(page.getByText("Uploading")).toHaveCount(0);
  await page.keyboard.type("Here it is.");
  await page.keyboard.press("Enter");
  await expect(page.locator(".message", { hasText: "Here it is." }).getByRole("link", { name: /pears.csv/ })).toBeVisible();

  // The title of a ticket is what was said, with names in place of what stands for them.
  await open(page, `chat/c/${channel}`);
  const said = page.locator(".message", { hasText: "leaks at the lid" });
  await said.hover();
  await said.getByRole("button", { name: "More for this message" }).click();
  await page.getByRole("menuitem", { name: "Make a ticket" }).click();
  await expect(page.getByRole("dialog").getByRole("textbox", { name: "Title" })).toHaveValue(/^Sam.* the pear press leaks at the lid\.$/);
});
