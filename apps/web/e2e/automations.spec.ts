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

test("a preview says how many issues it does not show", async ({ page }) => {
  const issue = {
    id: "00000000-0000-7000-8000-000000000001",
    identifier: "ENG-9999",
    title: "An issue gone quiet",
    state_id: "00000000-0000-7000-8000-000000000002",
  };
  await page.route("**/automation/preview", (route) =>
    route.fulfill({
      json: {
        close: { total: 4, hidden: 3, examples: [issue] },
        archive: { total: 0, hidden: 0, examples: [] },
      },
    }),
  );
  await page.goto("/demo/settings/automations?team=ENG");
  await page.getByRole("button", { name: "Try without changing anything" }).click();
  await page.getByRole("button", { name: "Preview" }).click();
  await expect(page.getByRole("link", { name: /ENG-9999 An issue gone quiet/ })).toBeVisible();
  await expect(page.getByText("3 others not shown: you cannot see them")).toBeVisible();
});
