import { readFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("figures follow the filter, and the same issues are exported", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Counted");
  for (const priority of [1, 1, 4]) {
    await send(page, "POST", `/workspaces/${ws}/issues`, {
      team_id: team.id,
      title: `${tag} ${priority}`,
      priority,
      estimate: 3,
    });
  }
  const words = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  await page.goto(`/demo/team/ENG?filter=${words}`);
  await page.getByRole("button", { name: "Insights" }).click();
  const panel = page.getByRole("complementary", { name: "Insights" });
  await expect(panel).toContainText("3 issues");
  await panel.getByLabel("Split by").selectOption("Priority");
  const bars = panel.getByRole("table", { name: "Issue count by priority" });
  await expect(bars.getByRole("row", { name: /Urgent/ })).toContainText("2");
  await panel.getByLabel("Measure").selectOption("estimate");
  await expect(panel).toContainText("9");
  await panel.getByRole("img", { name: /^Created and completed/ }).hover();
  await expect(panel.getByRole("status")).toContainText("Created");
  await page.screenshot({ path: "screens/insights-dark.png" });

  const download = page.waitForEvent("download");
  await page.getByRole("link", { name: "Export as CSV" }).click();
  const file = readFileSync(await (await download).path(), "utf8");
  expect(file.split("\r\n").filter(Boolean)).toHaveLength(4);
  expect(file).toContain(`"${tag} 4"`);
});

test("a CSV file is checked, imported and undone", async ({ page }) => {
  const tag = unique("Imported");
  await page.goto("/demo/settings/import");
  await page.getByLabel("Into team").selectOption({ label: "Engineering" });
  await page.getByLabel("CSV file").setInputFiles({
    name: "issues.csv",
    mimeType: "text/csv",
    buffer: Buffer.from(
      `Summary of work,Priority,Notes\n${tag} one,Urgent,hello\n${tag} two,Sideways,\n`,
    ),
  });
  // No column is called "title" until we say which one is.
  await expect(page.getByText("0 of 2 rows can be imported.")).toBeVisible();
  await page.getByLabel("What Summary of work feeds").selectOption("title");
  await page.getByLabel("What Notes feeds").selectOption("description");
  await expect(page.getByText("2 of 2 rows can be imported.", { exact: false })).toBeVisible();
  await expect(page.getByRole("list", { name: "Problems" })).toContainText("Sideways");
  await page.screenshot({ path: "screens/import-dark.png" });
  await page.getByRole("button", { name: "Import 2 issues" }).click();
  await expect(page.getByRole("status")).toContainText("2 issues imported");
  await page.getByRole("button", { name: "Undo import" }).click();
  await expect(page.getByText("Import undone")).toBeVisible();
});
