import { expect } from "@playwright/test";
import { signIn, test } from "./support";

test("a team's old triage address opens the one queue, until it is switched off", async ({
  page,
}) => {
  await signIn(page);
  await page.goto("/demo/team/ENG/triage");
  await expect(page).toHaveURL(/\/demo\/review\?team=ENG/);
  await expect(page.getByRole("combobox", { name: "Team" })).toHaveValue("ENG");
  await page.getByRole("combobox", { name: "Team" }).selectOption("");
  await expect(page).toHaveURL(/\/demo\/review$/);

  await page.goto("/demo/settings/preferences");
  await page.getByRole("switch", { name: "To review" }).click();
  await page.goto("/demo/team/ENG/triage");
  await expect(page).toHaveURL(/team\/ENG\/triage/);
  await expect(
    page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "To review" }),
  ).toHaveCount(0);
});
