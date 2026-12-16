import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("labels, teams and statuses are made and changed", async ({ page }) => {
  await page.goto("/demo/settings/labels");
  const label = unique("label");
  await page.getByLabel("Name of the new label").fill(label);
  await page.getByRole("button", { name: "Add label" }).click();
  const field = page.getByRole("textbox", { name: `Name of ${label}` });
  await expect(field).toBeVisible();
  await field.fill(`${label} renamed`);
  await field.press("Enter");
  await expect(page.getByRole("textbox", { name: `Name of ${label} renamed` })).toBeVisible();
  await page.getByRole("button", { name: `Delete ${label} renamed` }).click();
  await page.getByRole("button", { name: "Delete label" }).click();
  await expect(page.getByRole("textbox", { name: `Name of ${label} renamed` })).toHaveCount(0);

  await page.getByRole("link", { name: "Teams" }).click();
  const team = unique("Squad");
  const key = `S${Date.now().toString(36).slice(-4).toUpperCase()}`;
  await page.getByLabel("Name of the new team").fill(team);
  await page.getByLabel("Key of the new team").fill(key);
  await page.getByRole("button", { name: "Create team" }).click();
  await expect(page.getByRole("heading", { name: team, level: 2 })).toBeVisible();
  await page.getByRole("button", { name: "Add a started status" }).click();
  const added = page.getByRole("textbox", { name: "Name of New started status" });
  await added.fill("In Review");
  await added.press("Enter");
  await expect(page.getByRole("textbox", { name: "Name of In Review" })).toBeVisible();

  const scale = page.getByLabel("Estimate scale");
  await scale.selectOption({ label: "T-shirt sizes" });
  // The choice shows once the server has it.
  await expect(scale).toHaveValue("2");
  await page.reload();
  await expect(scale).toHaveValue("2");
});

test("an invitation brings someone in through its link", async ({ browser, page }) => {
  const email = `${unique("guest").replaceAll(" ", "-")}@demo.test`;
  await page.goto("/demo/settings/members");
  await page.getByRole("button", { name: "Invite", exact: true }).click();
  await page.getByRole("dialog").getByLabel("Email").fill(email);
  await page.getByRole("button", { name: "Send invitation" }).click();
  // A development server also shows the link it mailed.
  await expect(page.getByRole("figure", { name: "Invitation link" })).toBeVisible();
  await page.getByRole("button", { name: "Done" }).click();
  const waiting = page.getByRole("region", { name: "Pending invitations" });
  await expect(waiting.getByText(email)).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await waiting
    .getByRole("listitem")
    .filter({ hasText: email })
    .getByRole("button", { name: "Copy new link" })
    .click();
  await expect(page.getByText("New link copied")).toBeVisible();
  const link = await page.evaluate(() => navigator.clipboard.readText());
  const token = link.split("#")[1];

  const other = await browser.newContext();
  const guest = await other.newPage();
  await guest.goto(`/#/invite/${token}`);
  await guest.getByLabel("Email address").fill(email);
  await guest.getByRole("button", { name: /development server/ }).click();
  await guest.getByRole("button", { name: "Join the workspace" }).click();
  await expect(guest.getByRole("heading", { name: "My issues" })).toBeVisible();
  await other.close();
  // The member list follows by itself.
  await expect(page.getByLabel(`Role of ${email.split("@")[0]}`)).toBeVisible();
});

test("a key made for a tool works over MCP and is forgotten on leaving", async ({ page }) => {
  await page.goto("/demo/settings/connect");
  await page.getByRole("button", { name: "Create key" }).click();
  await expect(page.getByText("Key created")).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "Copy setup" }).click();
  const setup = await page.evaluate(() => navigator.clipboard.readText());
  const key = /Bearer (agt_[A-Za-z0-9_-]+)/.exec(setup)?.[1] ?? "";
  expect(key).not.toBe("");
  await expect(page.getByRole("figure", { name: "Setup" })).not.toContainText(key);
  const answer = await page.request.get("/api/web/session");
  expect(answer.ok()).toBe(true);
  const api = await page.request.get(
    `http://127.0.0.1:8097/api/v1/teams?workspace=${(await workspace(page)).ws}`,
    {
      headers: { authorization: `Bearer ${key}` },
    },
  );
  expect(api.status()).toBe(200);

  await page.getByRole("link", { name: "API tokens" }).click();
  const keys = page.getByRole("listitem");
  await expect(
    keys.filter({ hasText: "Claude Code" }).first().getByText("Agent", { exact: true }),
  ).toBeVisible();
  // A key for an automation tool may subscribe to events, which no other key may.
  const tool = unique("n8n e2e");
  await page.getByLabel("Name").fill(tool);
  await page.getByRole("button", { name: "Create key" }).click();
  const made = page.getByRole("figure", { name: "Automation key" });
  await expect(made).toBeVisible();
  await page.getByRole("button", { name: "Copy automation key" }).click();
  // The new key is listed with the scopes it may use.
  const row = page.getByRole("listitem").filter({ hasText: tool });
  await expect(row).toContainText("read write comment webhooks");
  await page.getByRole("link", { name: "Connections", exact: true }).click();
  await page.getByRole("link", { name: /Your agents/ }).click();
  await expect(page.getByRole("button", { name: "Create key" })).toBeVisible();
});

test("an agent is named when its key is made and renamed later", async ({ page }) => {
  await page.goto("/demo/settings/connect");
  const name = unique("Home bot");
  await page.getByLabel("Agent name").fill(name);
  await page.getByRole("button", { name: "Create key" }).click();
  await expect(page.getByText("Key created")).toBeVisible();
  const agents = page.getByRole("region", { name: "Agents" });
  const row = agents.getByRole("listitem").filter({ hasText: name });
  await expect(row).toBeVisible();

  const renamed = unique("Home control");
  await row.getByRole("button", { name: "Rename" }).click();
  await agents.getByLabel(`New name for ${name}`).fill(renamed);
  await agents.getByLabel(`New name for ${name}`).press("Enter");
  await expect(agents.getByRole("listitem").filter({ hasText: renamed })).toBeVisible();
  await expect(agents.getByText(name, { exact: true })).toHaveCount(0);
  // Its key is listed under the new name.
  await page.getByRole("link", { name: "API tokens" }).click();
  await expect(page.getByRole("listitem").filter({ hasText: renamed })).toContainText("Agent");
});

test("an admin sets who reaches pull requests and what bounds agents", async ({ page }) => {
  await page.goto("/demo/settings/agents");
  const rule = page.getByRole("combobox", { name: "Pull requests through agents" });
  const spend = page.getByRole("textbox", { name: "Credits for a run" });
  await rule.selectOption({ label: "Admins only" });
  await spend.fill("125");
  await spend.press("Enter");
  const reset = page.getByRole("button", { name: "Credits for a run: back to the default" });
  await expect(reset).toBeVisible();
  await page.reload();
  await expect(rule).toHaveValue("admins");
  await expect(spend).toHaveValue("125");
  await expect(
    page.getByText("A run stops after 15 minutes of work or 125 credits."),
  ).toBeVisible();
  // More than this server allows is said, and not saved.
  await spend.fill("300");
  await spend.press("Enter");
  await expect(page.getByRole("alert")).toContainText("from 1 credit to 200 credits");
  await reset.click();
  await expect(spend).toHaveValue("200");
  await rule.selectOption({ label: "Teams that use GitHub" });
  // The choice shows once the server has it.
  await expect(rule).toHaveValue("github_teams");
  await page.reload();
  await expect(rule).toHaveValue("github_teams");
});

test("every settings page opens", async ({ page }) => {
  const pages = [
    "preferences",
    "profile",
    "notifications",
    "connect",
    "agents",
    "labels",
    "templates",
    "workspace",
    "teams",
    "teams_/ENG",
    "members",
    "tokens",
    "github",
    "webhooks",
  ];
  for (const name of pages) {
    await page.goto(`/demo/settings/${name.replace("_", "")}`);
    await expect(page.getByRole("heading", { level: 2 }).first()).toBeVisible();
    await expect(page.getByText("Loading...")).toHaveCount(0);
    await page.screenshot({ path: `screens/settings-${name.split("/")[0]}.png` });
  }
  const { ws } = await workspace(page);
  await send(page, "GET", `/workspaces/${ws}/records/label`);
});
