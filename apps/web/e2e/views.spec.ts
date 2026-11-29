import { expect } from "@playwright/test";
import { send, showAsBoard, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a filtered list is saved as a view, starred, changed and deleted", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Viewed");
  for (const [name, priority] of [
    ["alpha", 1],
    ["beta", 4],
  ] as const) {
    await send(page, "POST", `/workspaces/${ws}/issues`, {
      team_id: team.id,
      title: `${tag} ${name}`,
      priority,
    });
  }
  const words = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  await page.goto(`/demo/team/ENG?filter=${words}`);
  await page.getByRole("button", { name: "Save view" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name").fill(tag);
  await dialog.getByLabel("Visible to").selectOption("workspace");
  await dialog.getByRole("button", { name: "Save view" }).click();
  await expect(page).toHaveURL(/\/view\//);
  const alpha = page.getByRole("link", { name: `${tag} alpha` });
  const beta = page.getByRole("link", { name: `${tag} beta` });
  await expect(alpha).toBeVisible();
  await expect(beta).toBeVisible();

  await page.getByRole("button", { name: "Add to favorites" }).click();
  const sidebar = page.getByRole("navigation", { name: "Main" });
  // Listed among the favorites, above the list of every view.
  await expect(sidebar.getByRole("link", { name: tag })).toHaveCount(2);
  // The server keeps it: it is still there once the page is loaded again.
  await page.reload();
  await expect(sidebar.getByRole("link", { name: tag })).toHaveCount(2);

  // What a browser kept before the server did is handed to it once.
  const view = new URL(page.url()).pathname.split("/view/")[1] ?? "";
  await page.getByRole("button", { name: "Remove from favorites" }).click();
  await expect(sidebar.getByRole("link", { name: tag })).toHaveCount(1);
  const key = `tracklet.favorites:${ws}`;
  await page.evaluate(
    ([key, id]) => localStorage.setItem(key, JSON.stringify([{ kind: "view", id, label: "Old" }])),
    [key, view] as const,
  );
  await page.reload();
  await expect(sidebar.getByRole("link", { name: tag })).toHaveCount(2);
  await expect.poll(() => page.evaluate((key) => localStorage.getItem(key), key)).toBeNull();

  // Trying a change keeps the view as it was until it is saved.
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("option", { name: "Priority" }).click();
  await page.getByRole("option", { name: /Urgent/ }).click();
  await page.keyboard.press("Escape");
  await expect(beta).toHaveCount(0);
  await page.getByRole("button", { name: "Discard" }).click();
  await expect(beta).toBeVisible();

  await showAsBoard(page);
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("button", { name: "Save changes" })).toHaveCount(0);
  await page.screenshot({ path: "screens/view-dark.png" });
  await page.reload();
  await page.getByRole("button", { name: "Display" }).click();
  await expect(page.getByRole("button", { name: "Board", pressed: true })).toBeVisible();
  await page.keyboard.press("Escape");

  // The workspace's own row, above those of the teams.
  await sidebar.getByRole("link", { name: "Views", exact: true }).first().click();
  await expect(page.getByRole("region", { name: "Workspace" })).toContainText(tag);
  await page.getByRole("region", { name: "Workspace" }).getByRole("link", { name: tag }).click();
  await page.getByRole("button", { name: "View actions" }).click();
  await page.getByRole("menuitem", { name: "Delete view" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(page).toHaveURL(/\/views$/);
  await expect(page.getByRole("main").getByRole("link", { name: tag })).toHaveCount(0);

  await expect(sidebar.getByRole("link", { name: tag })).toHaveCount(0);
});
