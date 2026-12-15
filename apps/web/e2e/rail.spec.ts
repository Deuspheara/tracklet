/** The desktop sidebar folds to an icon rail, keeps that choice, and ⌘B leaves the editor alone. */
import { expect, type Page } from "@playwright/test";
import { test } from "./support";

async function signInHere(page: Page) {
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill("ada0@demo.test");
  await page.getByRole("button", { name: /development server/ }).click();
  await expect(page.getByRole("heading", { name: "My issues" }).first()).toBeVisible();
}

const sidebarWidth = async (page: Page) =>
  Math.round(
    (await page.getByRole("complementary", { name: "Sidebar" }).boundingBox())?.width ?? 0,
  );

const railWidth = async (page: Page) =>
  Math.round((await page.getByRole("complementary", { name: "Tools" }).boundingBox())?.width ?? 0);

test("the rail stays, the sidebar folds with [ and ⌘B, and it is remembered", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await signInHere(page);
  await expect.poll(() => railWidth(page)).toBe(56);
  await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(190);

  await page.keyboard.press("[");
  await expect(page.getByRole("complementary", { name: "Sidebar" })).toHaveCount(0);
  await expect.poll(() => railWidth(page)).toBe(56);

  await page.reload();
  await expect(page.getByRole("heading", { name: "My issues" }).first()).toBeVisible();
  await expect(page.getByRole("complementary", { name: "Sidebar" })).toHaveCount(0);

  await page.keyboard.press("ControlOrMeta+b");
  await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(190);

  // The rail's own button folds it too, and its foot is there on every screen.
  await page.getByRole("button", { name: "Collapse sidebar" }).first().click();
  await expect(page.getByRole("complementary", { name: "Sidebar" })).toHaveCount(0);
  const rail = page.getByRole("complementary", { name: "Tools" });
  await expect(rail.getByRole("link", { name: "Settings" })).toBeVisible();
  await expect(rail.getByRole("button", { name: /Shortcuts/ })).toBeVisible();
});
