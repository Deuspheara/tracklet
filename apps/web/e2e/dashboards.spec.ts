import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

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

test("a chart a newer version wrote says so, stays stored and can still be read", async ({
  page,
}) => {
  const known = { kind: "number", scope: "all", measure: "count", slice: "status" };
  const newer = { kind: "heatmap", scope: "all", shade: { steps: 5 } };
  const name = unique("Newer");
  const { ws } = await workspace(page);
  const records = `/workspaces/${ws}/records`;
  const { ids } = await send(page, "POST", records, {
    writes: [
      {
        action: "insert",
        model: "dashboard",
        fields: { name, tiles: JSON.stringify([newer, known]), created_at: Date.now() },
      },
    ],
  });
  const id = ids[0] as string;

  await page.goto("/demo/dashboards");
  await expect(page.getByRole("link", { name: new RegExp(name) })).toContainText("2 charts");
  await page.getByRole("link", { name: new RegExp(name) }).click();
  const card = page.getByRole("region", { name: "Update needed" });
  await expect(card).toContainText("newer version of Tracklet");

  // Moving it and editing its neighbour leave it as it was written.
  await card.getByRole("button", { name: "Chart actions" }).click();
  await page.getByRole("menuitem", { name: "Move later" }).click();
  await expect(page.locator("main section").last()).toHaveAccessibleName("Update needed");
  const chart = page.locator("main section").first().getByRole("combobox", {
    name: "Chart",
    exact: true,
  });
  await chart.selectOption("trend");
  const storedTiles = async () => {
    const answer = await page.request.get(`/api/web${records}/dashboard`);
    const { rows } = await answer.json();
    return JSON.parse(rows.find((row: { id: string }) => row.id === id).tiles);
  };
  await expect.poll(storedTiles).toEqual([{ ...known, kind: "trend", segment: null }, newer]);
  await page.reload();
  await expect(chart).toHaveValue("trend");
  await expect(page.locator("main section").last()).toHaveAccessibleName("Update needed");

  // The public API still answers a tool's key, the newer kind included.
  await page.goto("/demo/settings/connect");
  await page.getByRole("button", { name: "Create key" }).click();
  await expect(page.getByText("Key created")).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "Copy setup" }).click();
  const setup = await page.evaluate(() => navigator.clipboard.readText());
  const key = /Bearer (agt_[A-Za-z0-9_-]+)/.exec(setup)?.[1] ?? "";
  const answer = await page.request.get(`http://127.0.0.1:8097/api/v1/dashboards?workspace=${ws}`, {
    headers: { authorization: `Bearer ${key}` },
  });
  expect(answer.ok(), await answer.text()).toBe(true);
  expect(JSON.stringify(await answer.json())).toContain('"kind":"heatmap"');
  await send(page, "POST", records, { writes: [{ action: "delete", model: "dashboard", id }] });
});
