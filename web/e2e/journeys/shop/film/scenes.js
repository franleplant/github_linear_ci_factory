/** What customers do, by name. `say` is a caption. */
export const scenes = {
  "a customer buys one of each": async ({ page, say }) => {
    await say("The customer adds a green tea");
    await page.getByRole("button", { name: "Add green tea" }).click();
    await say("And a black tea");
    await page.getByRole("button", { name: "Add black tea" }).click();
    await say("The page says what to pay");
    return `To pay for one of each: ${await page.locator("#total").textContent()}`;
  },
};
