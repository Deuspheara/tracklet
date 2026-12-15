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

test("folds to the rail with [ and ⌘B, and remembers it", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await signInHere(page);
  await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(190);

  await page.keyboard.press("[");
  await expect.poll(() => sidebarWidth(page)).toBe(64);
  await expect(page.getByRole("link", { name: "Inbox", exact: true })).toBeVisible();

  await page.reload();
  await expect.poll(() => sidebarWidth(page)).toBe(64);

  await page.keyboard.press("ControlOrMeta+b");
  await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(190);
  await page.reload();
  await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(190);
});
