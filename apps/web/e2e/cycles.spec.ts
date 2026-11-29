import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a cycle is planned, filled, described and archived", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Sprint");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: `${tag} work`,
  });
  await page.goto("/demo/team/ENG");
  await page
    .getByRole("navigation", { name: "Main" })
    .locator('a[href$="/team/ENG/cycles"]')
    .click();

  await page.getByRole("button", { name: "New cycle" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name").fill(tag);
  // The suggested start follows the last cycle, so it overlaps nothing.
  await dialog.getByRole("button", { name: "Create cycle" }).click();
  await page.getByRole("link", { name: new RegExp(tag) }).click();
  await expect(page.getByText("No issues in this cycle yet")).toBeVisible();

  await page.getByRole("button", { name: "Add issues" }).click();
  const search = page.getByRole("dialog", { name: "Add to the cycle" });
  await search.getByRole("combobox").fill(`${tag} work`);
  await search.getByRole("option", { name: new RegExp(made.identifier) }).click();
  await expect(page.getByRole("link", { name: `${tag} work` })).toBeVisible();
  await expect(page.getByText("0 of 1 done")).toBeVisible();

  const about = page.getByRole("textbox", { name: "Cycle description" });
  await about.fill("Close the gaps");
  // Leaving by a reload before the answer would cut the write off.
  const written = page.waitForResponse((r) => r.url().endsWith("/records") && r.status() === 200);
  await about.press("Enter");
  await written;
  await page.screenshot({ path: "screens/cycle-dark.png" });
  await page.reload();
  await expect(about).toHaveValue("Close the gaps");

  await page.getByRole("button", { name: "Roll over" }).click();
  await expect(page.getByText(/^Rolled 1 issue over to /)).toBeVisible();
  await expect(page.getByText("0 of 0 done")).toBeVisible();

  await page.getByRole("button", { name: "Cycle actions" }).click();
  await page.getByRole("menuitem", { name: "Archive cycle" }).click();
  await expect(page).toHaveURL(/\/team\/ENG\/cycles$/);
  await expect(page.getByRole("link", { name: new RegExp(tag) })).toHaveCount(0);
});
