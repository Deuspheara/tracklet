import { expect, type Page } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

async function addFilter(page: Page, field: string, ...values: (string | RegExp)[]) {
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("option", { name: field }).click();
  for (const value of values) await page.getByRole("option", { name: value }).click();
  await page.keyboard.press("Escape");
  await expect(page.locator("[cmdk-item]")).toHaveCount(0);
}

/** Two issues nobody else's tests make: urgent and assigned, and low and nobody's. */
async function pair(page: Page) {
  const { ws, team, directory } = await workspace(page);
  const tag = unique("Filtered");
  const make = (name: string, priority: number, assignee_id: string | null) =>
    send(page, "POST", `/workspaces/${ws}/issues`, {
      team_id: team.id,
      title: `${tag} ${name}`,
      priority,
      assignee_id,
    });
  await make("alpha", 1, directory.me.user_id);
  await make("beta", 4, null);
  return tag;
}

test("conditions combine, flip their operator and survive a reload", async ({ page }) => {
  const tag = await pair(page);
  // Newest first and ungrouped, so the pair stays on screen however wide the filter gets.
  const flat = encodeURIComponent(JSON.stringify({ grouping: "None", ordering: "Created" }));
  await page.goto(`/demo/team/ENG?display=${flat}`);
  const alpha = page.getByRole("link", { name: `${tag} alpha` });
  const beta = page.getByRole("link", { name: `${tag} beta` });

  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("option", { name: "Content" }).click();
  await page.keyboard.type(tag);
  await page.getByRole("option", { name: `Contains “${tag}”` }).click();
  await page.keyboard.press("Escape");
  await expect(alpha).toBeVisible();
  await expect(beta).toBeVisible();

  await addFilter(page, "Priority", /Urgent/);
  await expect(beta).toHaveCount(0);
  const priority = page.getByRole("group", { name: "Priority filter" });
  await priority.getByRole("button", { name: "is", exact: true }).click();
  await page.getByRole("menuitem", { name: "is not" }).click();
  await expect(alpha).toHaveCount(0);
  await expect(beta).toBeVisible();

  await page.reload();
  await expect(beta).toBeVisible();
  await expect(alpha).toHaveCount(0);

  // "Any" of the two conditions admits both again.
  await page.getByRole("button", { name: "Match all" }).click();
  await expect(alpha).toBeVisible();
  await page.screenshot({ path: "screens/filters-dark.png" });
  await page.getByRole("button", { name: "Clear" }).click();
  await expect(page).not.toHaveURL(/filter=/);
});

test("a list regroups, shows other properties and keeps the choice", async ({ page }) => {
  const tag = await pair(page);
  const words = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  await page.goto(`/demo/team/ENG?filter=${words}`);
  await page.getByRole("button", { name: "Display" }).click();
  const display = page.getByRole("dialog");
  await display.getByLabel("Grouping", { exact: true }).selectOption("Priority");
  await display.getByLabel("Sub-grouping").selectOption("Assignee");
  await display.getByRole("button", { name: "ID", exact: true }).click();
  await page.keyboard.press("Escape");

  await expect(page.getByRole("button", { name: /^Urgent 1/ })).toBeVisible();
  await expect(page.getByRole("button", { name: /^No assignee 1/ })).toBeVisible();
  await expect(page.getByText(/^ENG-\d+$/)).toHaveCount(0);
  await page.screenshot({ path: "screens/grouped-dark.png" });

  // Chosen here, it is remembered without the address saying so.
  await page.goto("/demo/team/ENG");
  await expect(page.getByRole("button", { name: /^Urgent \d+/ })).toBeVisible();

  // The board follows the grouping, and a drop sets what the columns stand for.
  await page.goto(`/demo/team/ENG?filter=${words}`);
  await page.getByRole("button", { name: "Board" }).click();
  const row = page.getByRole("region", { name: "No assignee" });
  const card = row.getByRole("article", { name: new RegExp(`${tag} beta`) });
  const high = page.getByRole("region", { name: "Urgent" }).last();
  await card.dragTo(row.getByRole("region", { name: "Low" }).getByRole("heading"));
  await expect(card).toBeVisible();
  await expect(high).toBeVisible();

  await page.getByRole("button", { name: "Display" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Reset" }).click();
});
