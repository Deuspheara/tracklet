import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a new issue starts from a template, is kept as a draft, then filed to repeat", async ({
  page,
}) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Weekly");
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [
      {
        action: "insert",
        model: "issue_template",
        fields: {
          team_id: team.id,
          name: tag,
          title: `${tag} review`,
          description: "## Agenda\n- numbers",
          priority: 2,
          sub_issues: "Collect\nPresent",
        },
      },
    ],
  });
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  await page.keyboard.press("c");
  const dialog = page.getByRole("dialog").first();
  await dialog.getByRole("button", { name: "Template" }).click();
  await page.getByRole("option", { name: tag }).click();
  await expect(dialog.getByLabel("Issue title")).toHaveValue(`${tag} review`);
  await expect(dialog.getByRole("heading", { name: "Agenda" })).toBeVisible();
  await expect(dialog.getByLabel("Sub-issues")).toHaveValue("Collect\nPresent");
  await page.screenshot({ path: "screens/composer-dark.png" });
  await dialog.getByRole("button", { name: "Save draft" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page
    .getByRole("navigation", { name: "Main" })
    .getByRole("link", { name: /^Drafts/ })
    .click();
  await page
    .getByRole("button", { name: new RegExp(`${tag} review`) })
    .first()
    .click();
  await expect(dialog.getByRole("heading", { name: "Agenda" })).toBeVisible();
  await dialog.getByRole("button", { name: "Repeat" }).click();
  await page.getByLabel("Repeats").selectOption({ label: "By the week" });
  await page.keyboard.press("Escape");
  await expect(dialog.getByRole("button", { name: "Repeat" })).toHaveText("Every week");
  await dialog.getByRole("button", { name: "Create issue" }).click();
  await page.getByRole("button", { name: "View issue" }).click();
  await expect(page.getByRole("region", { name: "Sub-issues" })).toContainText("Collect");
  const description = page.getByRole("region", { name: "Description" });
  await expect(description.getByRole("heading", { name: "Agenda" })).toBeVisible();
  // Filed, the draft is gone.
  await page.goto("/demo/drafts");
  await expect(page.getByRole("button", { name: new RegExp(`${tag} review`) })).toHaveCount(0);

  await page.goto("/demo/settings/automations?team=ENG");
  const series = page.getByRole("region", { name: "Recurring issues" });
  await expect(series).toContainText(`${tag} review`);
  await expect(series).toContainText("Every week");
});
