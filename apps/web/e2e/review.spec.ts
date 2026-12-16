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

test("a request decided elsewhere says so and leaves the list", async ({ page }) => {
  await signIn(page);
  let decidedElsewhere = false;
  const approval = {
    id: "00000000-0000-0000-0000-000000000001",
    why: "external",
    tool: "link_pr_to_issue",
    run_id: null,
    summary: "Link acme/app#1 to ENG-1",
    effect: "external",
    rows: 1,
    requested_for: "00000000-0000-0000-0000-000000000002",
    requested_name: "Ada",
    created_at: Date.now(),
    expires_at: Date.now() + 3_600_000,
    hidden: false,
  };
  await page.route("**/api/web/workspaces/*/review*", (route) =>
    route.fulfill({
      json: {
        items: decidedElsewhere
          ? []
          : [{ kind: "approval", at: approval.created_at, team_id: null, approval }],
        teams: [],
        snoozed: 0,
      },
    }),
  );
  await page.route("**/ai/approvals/*", (route) => {
    decidedElsewhere = true;
    return route.fulfill({ status: 404, json: { error: "no such approval waiting" } });
  });

  await page.goto("/demo/review");
  await page.getByRole("button", { name: "Approve", exact: true }).click();
  await expect(page.getByText("Already handled. The list has been refreshed.")).toBeVisible();
  await expect(page.getByText("Link acme/app#1 to ENG-1")).toHaveCount(0);
});

test("a waiting change is shown before and after", async ({ page }) => {
  await signIn(page);
  const approval = {
    id: "00000000-0000-0000-0000-000000000001",
    why: "confirm",
    tool: "update_issue",
    run_id: null,
    summary: "Change ENG-1",
    effect: "write",
    rows: 1,
    requested_for: "00000000-0000-0000-0000-000000000002",
    requested_name: "Ada",
    created_at: Date.now(),
    expires_at: Date.now() + 3_600_000,
    hidden: false,
    diff: [
      { field: "priority", from: "No priority", to: "High" },
      { field: "assignee_id", from: null, to: "Ada" },
    ],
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
  await page.goto("/demo/review");
  const card = page.getByRole("listitem").filter({ hasText: "Change ENG-1" });
  await expect(card.getByRole("term")).toHaveText(["Priority", "Assignee"]);
  await expect(card.getByRole("definition").first()).toHaveText("BeforeNo priorityAfterHigh");
});

test("while editing, only the line that names the request stays", async ({ page }) => {
  await signIn(page);
  const approval = {
    id: "00000000-0000-0000-0000-000000000001",
    why: "confirm",
    tool: "create_issue",
    run_id: null,
    summary: 'Create issue\nlabels: ["Bug"]\ntitle: Late reminder',
    effect: "write",
    rows: 1,
    requested_for: "00000000-0000-0000-0000-000000000002",
    requested_name: "Ada",
    created_at: Date.now(),
    expires_at: Date.now() + 3_600_000,
    hidden: false,
    input: { title: "Late reminder", labels: ["Bug"] },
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
  await page.goto("/demo/review");
  await expect(page.getByText("title: Late reminder")).toBeVisible();
  await page.getByRole("button", { name: "Edit" }).click();
  await expect(page.getByText("title: Late reminder")).toHaveCount(0);
  await expect(page.getByText("Create issue", { exact: true })).toBeVisible();
  await expect(page.getByText('labels: ["Bug"]')).toBeVisible();
});
