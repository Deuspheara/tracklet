import { expect } from "@playwright/test";
import { signIn, test, unique } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a dashboard is made, its charts changed, and deleted", async ({ page }) => {
  await page.goto("/demo/dashboards");
  await page.getByRole("button", { name: "New dashboard" }).click();
  await expect(page).toHaveURL(/\/dashboard\//);
  const charts = page.locator("main section");
  await expect(charts).toHaveCount(4);
  await expect(page.getByRole("table", { name: "Issue count by status" })).toBeVisible();
  // The third chart arrives stacked.
  await expect(
    page.getByRole("region", { name: "Issue count by assignee · All issues" }).getByRole("list"),
  ).toBeVisible();
  await page.screenshot({ path: "screens/dashboard-dark.png", fullPage: true });

  const name = unique("Health");
  const field = page.getByRole("textbox", { name: "Dashboard name" });
  await field.fill(name);
  await field.press("Enter");

  const first = charts.first();
  await first.getByRole("combobox", { name: "Issues counted" }).selectOption({ label: "Design" });
  await expect(first).toHaveAccessibleName("Issue count by status · Design");
  await first.getByRole("combobox", { name: "Chart", exact: true }).selectOption("number");
  await expect(first.getByText(/^\d+ issues$/)).toBeVisible();

  await page.getByRole("button", { name: "Add chart" }).click();
  await expect(charts).toHaveCount(5);
  await charts.last().getByRole("button", { name: "Chart actions" }).click();
  await page.getByRole("menuitem", { name: "Remove chart" }).click();
  await expect(charts).toHaveCount(4);

  await page.reload();
  await expect(field).toHaveValue(name);
  await expect(charts.first()).toHaveAccessibleName("Issue count · Design");

  await page.getByRole("button", { name: "Delete dashboard" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(page).toHaveURL(/\/dashboards$/);
  await expect(page.getByRole("link", { name: new RegExp(name) })).toHaveCount(0);
});
