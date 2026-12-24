// Whatever people write, in any script, stays as they wrote it and reads in its own direction (QUAL-9).
import { expect, test } from "./film";
import { Agent, open, signIn } from "./product";

const texts = [
  { what: "Arabic", text: "أصلح صفحة الدفع قبل يوم الخميس", dir: "rtl", word: "الدفع" },
  { what: "Hebrew with a name in Latin letters", text: "לתקן את checkout לפני יום שישי", dir: "rtl", word: "checkout" },
  { what: "Japanese", text: "支払いページを直してください", dir: "ltr", word: "支払いページを直してください" },
  { what: "Hindi", text: "भुगतान पृष्ठ को ठीक करें", dir: "ltr", word: "भुगतान" },
  { what: "Vietnamese, with its marks as separate characters", text: "Sửa trang thanh toán".normalize("NFD"), dir: "ltr", word: "thanh" },
  { what: "letters outside the first plane, and a family of one sign", text: "𝔉𝔦𝔵 𐐔𐐯𐑅𐐨𐑉𐐯𐐻 👩‍👩‍👧‍👦 today", dir: "ltr", word: "today" },
] as const;

test("what people write in any script stays as it is, reads in its own direction, and is found", async ({ page, request }) => {
  await signIn(page);
  const sam = Agent.owner(request);
  await sam.use("access_create_team", { name: "Scripts", handle: "scripts", visibility: "organization" });
  const { id: channel } = await sam.use("chat_create_channel", { name: "scripts", purpose: "Any script", teams: ["scripts"] });
  for (const { what, text, dir, word } of texts) {
    await test.step(what, async () => {
      const { id } = await sam.use("tickets_create", { team: "scripts", title: text });
      await open(page, `tickets/t/${id}`);
      const title = page.locator("#main h1").first();
      await expect(title).toHaveText(text);
      await expect(title.getByText(text, { exact: true }).last(), "the title").toHaveCSS("direction", dir);

      // As a person types it, and not as a program sends it.
      await open(page, `chat/c/${channel}`);
      const box = page.getByRole("textbox", { name: "Write to scripts" });
      await box.fill(text);
      await box.press("Enter");
      const said = page.locator("#main").getByText(text, { exact: true }).last();
      await expect(said).toBeVisible();
      await expect(said, "the message").toHaveCSS("direction", dir);

      await expect.poll(async () => JSON.stringify(await sam.use("search_find", { text: word })), { timeout: 10_000 }).toContain(id);
    });
  }
});
