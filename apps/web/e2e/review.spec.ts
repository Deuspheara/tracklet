import { expect } from "@playwright/test";
import { signIn, test } from "./support";

test("a team's old triage address opens the one queue, until it is switched off", async ({
  page,
}) => {
  await signIn(page);
  await page.goto("/demo/team/ENG/triage");
  await expect(page).toHaveURL(/\/demo\/review\?team=ENG/);
  const team = page.getByRole("button", { name: /^Team:/ });
  await expect(team).not.toHaveText("All teams");
  await team.click();
  await page.getByRole("menuitemradio", { name: "All teams" }).click();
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
  await page.getByRole("button", { expanded: false, name: /Link pull request/ }).click();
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
  await card.getByRole("button", { name: /Change ENG-1/ }).press("Enter");
  await expect(card.getByRole("term")).toHaveText(["Priority", "Assignee"]);
  await expect(card.getByRole("definition").first()).toHaveText("Before No priority→ After High");
});

/** One waiting request to create an issue, the same one `copies` times. */
const creating = (copies: number) =>
  Array.from({ length: copies }, (_, n) => ({
    kind: "approval",
    at: Date.now(),
    team_id: null,
    approval: {
      id: `00000000-0000-0000-0000-00000000000${n + 1}`,
      why: "confirm",
      tool: "create_issue",
      run_id: null,
      summary: 'Create an issue\nlabels: ["Bug"]\ntitle: Late reminder',
      effect: "write",
      rows: 1,
      requested_for: "00000000-0000-0000-0000-000000000002",
      requested_name: "Ada",
      created_at: 0,
      expires_at: 4_000_000_000_000,
      hidden: false,
      input: { title: "Late reminder", labels: ["Bug"] },
    },
  }));

test("an open request says its fields, also while one is edited", async ({ page }) => {
  await signIn(page);
  await page.route("**/api/web/workspaces/*/review*", (route) =>
    route.fulfill({ json: { items: creating(1), teams: [], snoozed: 0 } }),
  );
  await page.goto("/demo/review");
  await page.getByRole("button", { name: /Create issue Late reminder/ }).click();
  await expect(page.getByRole("definition")).toHaveText('["Bug"]');
  await page.getByRole("button", { name: "Edit" }).click();
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue("Late reminder");
  await expect(page.getByText('labels: ["Bug"]')).toBeVisible();
});

test("identical requests open before any of them is decided", async ({ page }) => {
  await signIn(page);
  await page.route("**/api/web/workspaces/*/review*", (route) =>
    route.fulfill({ json: { items: creating(3), teams: [], snoozed: 0 } }),
  );
  const sent: unknown[] = [];
  await page.route("**/ai/approvals/*", (route) => {
    sent.push(route.request().postDataJSON());
    return route.fulfill({ status: 409, json: { error: "not now" } });
  });
  await page.goto("/demo/review");
  await expect(page.getByText("×3")).toBeVisible();
  await page.getByRole("button", { name: "Approve", exact: true }).click();
  await expect(page.getByRole("button", { name: "Approve", exact: true })).toHaveCount(3);
  expect(sent).toEqual([]);

  // A refusal asks for its reason first, and can be left.
  await page.getByRole("button", { name: "Reject", exact: true }).first().click();
  const why = page.getByRole("textbox", { name: "Reason if refused (optional)" });
  await why.press("Escape");
  await expect(why).toHaveCount(0);
  await page.getByRole("button", { name: "Reject", exact: true }).first().click();
  await why.fill("Not this week.");
  await why.press("Enter");
  await expect(page.getByRole("alert")).toBeVisible();
  expect(sent).toEqual([{ approve: false, reason: "Not this week." }]);
});
