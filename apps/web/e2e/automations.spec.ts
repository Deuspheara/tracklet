import { expect } from "@playwright/test";
import { send, signIn, test, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a rule can be tried with typed values, and nothing is saved", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const stored = () => send(page, "GET", `/workspaces/${ws}/records/team_automation`);
  const before = await stored();

  await page.goto("/demo/settings/automations?team=ENG");
  await page.getByRole("button", { name: "Try without changing anything" }).click();
  await page.getByLabel("Close unchanged issues").selectOption("30");
  await page.getByLabel("Archive closed issues").selectOption("30");
  const asked = page.waitForResponse((r) => r.url().endsWith(`/${team.id}/automation/preview`));
  await page.getByRole("button", { name: "Preview" }).click();
  const answer = await asked;
  expect(answer.request().postDataJSON()).toEqual({
    close_after_days: 30,
    archive_after_days: 30,
  });
  const found = await answer.json();
  await expect(
    page.getByText(new RegExp(`^Would close ${found.close.total} issues?$`)),
  ).toBeVisible();
  await expect(
    page.getByText(new RegExp(`^Would archive ${found.archive.total} issues?$`)),
  ).toBeVisible();
  await expect(page.getByText(/not the notifications or webhooks/)).toBeVisible();
  expect(await stored()).toEqual(before);

  // An answer does not stay beside values it was not asked for.
  await page.getByLabel("Close unchanged issues").selectOption("90");
  await expect(page.getByText(/^Would close/)).toHaveCount(0);
});

const issue = (n: number) => ({
  id: `00000000-0000-7000-8000-00000000000${n}`,
  identifier: `ENG-999${n}`,
  title: "An issue gone quiet",
  state_id: "00000000-0000-7000-8000-000000000000",
});

test("a preview shows it is loading, then announces what it cannot show", async ({ page }) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/automation/preview", async (route) => {
    await held;
    await route.fulfill({
      json: {
        // Every affected issue hidden, then only some of them.
        close: { total: 3, hidden: 3, examples: [] },
        archive: { total: 23, hidden: 1, examples: [1, 2, 3, 4, 5].map(issue) },
      },
    });
  });
  await page.goto("/demo/settings/automations?team=ENG");
  await page.getByRole("button", { name: "Try without changing anything" }).click();
  // Screen readers only announce what appears inside a region that was already there.
  const announced = page
    .getByRole("region", { name: "Issues", exact: true })
    .locator('[aria-live="polite"]');
  await expect(announced).toHaveCSS("display", "flex");
  await page.getByRole("button", { name: "Preview" }).click();
  const pending = page.getByRole("button", { name: "Loading..." });
  await expect(pending).toHaveAttribute("aria-disabled", "true");
  await expect(pending).toHaveCSS("opacity", "0.4");
  release();

  await expect(announced).toContainText("Would close 3 issues");
  await expect(announced).toContainText("3 of them you cannot see");
  await expect(announced).toContainText("1 of them you cannot see");
  await expect(page.getByRole("list", { name: "Would close 3 issues" })).toHaveCount(0);
  const archived = page.getByRole("list", { name: "Would archive 23 issues" });
  await expect(archived.getByRole("listitem")).toHaveCount(5);
});
