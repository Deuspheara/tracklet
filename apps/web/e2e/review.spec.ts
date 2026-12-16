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

test("an agent's text is edited, then approved", async ({ page }) => {
  await signIn(page);
  const approval = {
    id: "00000000-0000-0000-0000-000000000001",
    why: "external",
    tool: "link_pr_to_issue",
    run_id: null,
    summary: "Link acme/app#1 to ENG-1 and comment on it",
    effect: "external",
    rows: 1,
    requested_for: "00000000-0000-0000-0000-000000000002",
    requested_name: "Ada",
    created_at: Date.now(),
    expires_at: Date.now() + 3_600_000,
    hidden: false,
    input: { issue: "ENG-1", pull_request: "acme/app#1", comment: "First." },
  };
  await page.route("**/api/web/workspaces/*/review*", (route) =>
    route.fulfill({
      json: {
        items: [{ kind: "approval", at: approval.created_at, team_id: null, approval }],
        teams: [],
        snoozed: 0,
      },
    }),
  );
  let sent: unknown;
  await page.route("**/ai/approvals/*", (route) => {
    sent = route.request().postDataJSON();
    return route.fulfill({
      status: 409,
      json: { error: "the edited change touches something else than what was shown" },
    });
  });

  await page.goto("/demo/review");
  await page.getByRole("button", { name: "Edit" }).click();
  await expect(page.getByRole("textbox", { name: "issue" })).toHaveCount(0);
  await page.getByRole("textbox", { name: "Comment" }).fill("Edited by a person.");
  await page.getByRole("button", { name: "Approve", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("The request is still waiting.");
  expect(sent).toEqual({
    approve: true,
    input: { issue: "ENG-1", pull_request: "acme/app#1", comment: "Edited by a person." },
  });
});
