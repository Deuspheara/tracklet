import { expect } from "@playwright/test";
import { signIn, test, unique } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("an initiative gathers projects, nests, and its update shows in the pulse", async ({
  page,
}) => {
  const [parent, child] = [unique("Grow"), unique("Retain")];
  const create = async (name: string) => {
    await page.goto("/demo/initiatives");
    await page.getByRole("button", { name: "New initiative" }).click();
    const dialog = page.getByRole("dialog");
    await dialog.getByLabel("Name").fill(name);
    await dialog.getByRole("button", { name: "Create initiative" }).click();
    await expect(page.getByRole("textbox", { name: "Initiative name" })).toHaveValue(name);
  };
  await create(parent);
  await create(child);

  const rail = page.getByRole("complementary", { name: "Properties" });
  await rail.getByRole("button", { name: "Parent: none" }).click();
  await page.getByRole("option", { name: parent }).click();
  await expect(rail.getByRole("button", { name: `Parent: ${parent}` })).toBeVisible();
  await rail.getByRole("button", { name: /^Status:/ }).click();
  await page.getByRole("option", { name: "Active" }).click();
  await expect(rail.getByRole("button", { name: "Status: Active" })).toBeVisible();

  const projects = page.getByRole("region", { name: "Projects" });
  await projects.getByRole("button", { name: "Add projects" }).click();
  await page.getByRole("option", { name: "Project Atlas" }).click();
  await page.keyboard.press("Escape");
  await expect(projects.getByRole("link", { name: /Project Atlas/ })).toBeVisible();

  const updates = page.getByRole("region", { name: "Updates" });
  await updates.getByRole("textbox", { name: "New update" }).fill(`News of ${child}`);
  await updates.getByRole("button", { name: "Post update" }).click();
  await expect(updates.getByRole("listitem")).toContainText(child);
  await page.screenshot({ path: "screens/initiative-dark.png" });

  await page.goto("/demo/initiatives");
  // The parent counts its child's project.
  await expect(page.getByRole("listitem").filter({ hasText: parent })).toContainText("0 projects");
  await expect(page.getByRole("listitem").filter({ hasText: child })).toContainText("1 project");
  await page.goto("/demo/pulse");
  await expect(page.getByRole("list", { name: "Updates" })).toContainText(`News of ${child}`);
});
