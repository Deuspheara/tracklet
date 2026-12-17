import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test("the journal shows a change and takes it back", async ({ page }) => {
  await signIn(page);
  const { ws, team } = await workspace(page);
  const tag = unique("Journaled");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
  });
  await send(page, "PATCH", `/workspaces/${ws}/issues/${made.id}`, { priority: 2 });

  await page.goto("/demo/journal");
  const lines = page
    .getByRole("list", { name: "Activity" })
    .getByRole("listitem")
    .filter({ hasText: tag });
  await expect(lines).toHaveCount(2);
  // The creation can never be undone: the line says so to screen readers, and shows it on
  // hover and on keyboard focus only.
  const note = lines.last().getByText("Cannot be undone");
  const link = lines.last().getByRole("link");
  await page.mouse.move(0, 0);
  await expect(note).toHaveCSS("opacity", "0");
  await lines.last().hover();
  await expect(note).toHaveCSS("opacity", "1");
  await page.mouse.move(0, 0);
  await expect(note).toHaveCSS("opacity", "0");
  await link.focus();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Tab");
  await expect(link).toBeFocused();
  await expect(note).toHaveCSS("opacity", "1");
  await link.blur();
  await expect(note).toHaveCSS("opacity", "0");
  const undo = lines.first().getByRole("button", { name: `Undo this on ${made.identifier}` });
  await undo.click();
  await expect(page.getByText("Undone", { exact: true })).toBeVisible();
  // The priority is back, and the old line says why it cannot be undone a second time.
  await expect(lines).toHaveCount(3);
  await expect(lines.nth(1)).toContainText("Changed again since");
  await expect(lines.nth(1).getByRole("button")).toBeDisabled();

  await page.getByText("Agents", { exact: true }).click();
  await expect(lines).toHaveCount(0);
});

test("without the journal, my issues keeps the previous activity list", async ({ page }) => {
  await signIn(page);
  await page.goto("/demo/settings/preferences");
  await page.getByRole("switch", { name: "Activity log" }).click();
  await expect(
    page.getByRole("navigation", { name: "Main" }).getByRole("link", { name: "Activity log" }),
  ).toHaveCount(0);
  await page.goto("/demo/journal");
  await expect(page).toHaveURL(/my-issues\?tab=activity/);
  await expect(page.getByRole("list", { name: "Activity" })).toBeVisible();
});
