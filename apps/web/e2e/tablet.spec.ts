/**
 * Tablets (a finger as the pointer, from 768px): the rail or the full sidebar, the list and the
 * issue side by side from 840px, and 44px touch targets. Leaves pictures in `screens/` to set
 * beside the prototype's (TRK-228).
 */
import { expect, type Page } from "@playwright/test";
import { test } from "./support";

const shot = (page: Page, name: string) =>
  page.screenshot({ path: `screens/tablet-${name}.png`, animations: "disabled" });

const touch = { hasTouch: true, isMobile: true };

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

/** Opens the first issue of the list beside it, and returns its identifier. */
async function openFirst(page: Page) {
  const link = page.locator("[data-issue-row]").first().getByRole("link").first();
  await link.waitFor();
  const id = (await link.getAttribute("href"))?.split("/").pop() ?? "";
  await link.click();
  await expect(page).toHaveURL(new RegExp(`[?&]issue=${id}`));
  return id;
}

async function settled(page: Page) {
  await expect(page.getByRole("status", { name: /Loading/ })).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
}

test.describe("13 inch iPad, landscape", () => {
  test.use({ viewport: { width: 1376, height: 1032 }, ...touch });

  test("full sidebar, list beside the issue, folds to the rail", async ({ page }) => {
    await signInHere(page);
    await expect(page.locator("html")).toHaveAttribute("data-form", "tablet");
    await expect.poll(() => sidebarWidth(page)).toBe(260);
    // Sidebar rows grow to 36px for a finger.
    const mine = page.getByRole("link", { name: "My issues" });
    expect(Math.round((await mine.boundingBox())?.height ?? 0)).toBe(36);

    const id = await openFirst(page);
    const pane = page.getByRole("region", { name: "Open issue" });
    await expect(pane.getByRole("textbox", { name: "Title" })).toBeVisible();
    await expect(page.locator(`[data-issue-open]`)).toHaveCount(1);
    await settled(page);
    await shot(page, "ipad13-landscape-my-issues");

    // Reload keeps the open issue.
    await page.reload();
    await expect(pane.getByRole("textbox", { name: "Title" })).toBeVisible();
    await expect(page.getByRole("heading", { level: 1 }).last()).toContainText(id);

    // `[` folds the sidebar to the rail.
    await page.keyboard.press("[");
    await expect.poll(() => sidebarWidth(page)).toBe(64);
    await settled(page);
    await shot(page, "ipad13-landscape-rail");

    await page.goto("/demo/inbox");
    await page.keyboard.press("[");
    await settled(page);
    await shot(page, "ipad13-landscape-inbox");
  });
});

test.describe("13 inch iPad, portrait", () => {
  test.use({ viewport: { width: 1032, height: 1376 }, ...touch });

  test("rail, split, chips under the title", async ({ page }) => {
    await signInHere(page);
    await expect.poll(() => sidebarWidth(page)).toBe(64);
    await openFirst(page);
    const pane = page.getByRole("region", { name: "Open issue" });
    await expect(pane.getByRole("group", { name: "Properties" })).toBeVisible();
    await settled(page);
    await shot(page, "ipad13-portrait-split");

    // The rail's menu opens the full sidebar over the page.
    await page.getByRole("button", { name: "Open sidebar" }).click();
    await expect(page.getByRole("button", { name: "Close sidebar" })).toBeVisible();
    await settled(page);
    await shot(page, "ipad13-portrait-sidebar");
  });

  test("44px touch targets", async ({ page }) => {
    await signInHere(page);
    // The rail's buttons are 44px.
    const rail = page.getByRole("link", { name: "Inbox", exact: true });
    const box = await rail.boundingBox();
    expect(Math.round(box?.width ?? 0)).toBe(44);
    // An icon button keeps its 28px look and takes a touch 8px around it.
    const filter = page.getByRole("button", { name: "Toggle sidebar" });
    const b = await filter.boundingBox();
    if (!b) throw new Error("no sidebar button");
    expect(Math.round(b.width)).toBe(28);
    const hit = await page.evaluate(
      ({ x, y }) => document.elementFromPoint(x, y)?.closest("button")?.getAttribute("aria-label"),
      { x: b.x + b.width / 2, y: b.y - 6 },
    );
    expect(hit).toBe("Toggle sidebar");
  });
});

test.describe("Android tablet, landscape", () => {
  test.use({ viewport: { width: 1280, height: 800 }, ...touch });

  test("team list beside the issue", async ({ page }) => {
    await signInHere(page);
    await expect.poll(() => sidebarWidth(page)).toBe(260);
    await page.goto("/demo/team/ENG");
    await openFirst(page);
    await settled(page);
    await shot(page, "android-landscape-team");
    await page.goto("/demo/projects");
    await expect(page.getByRole("heading", { name: "Projects" })).toBeVisible();
    await settled(page);
    await shot(page, "android-landscape-projects");
  });
});

test.describe("Android tablet, portrait", () => {
  test.use({ viewport: { width: 800, height: 1280 }, ...touch });

  test("one pane: the list, then the issue with a way back", async ({ page }) => {
    await signInHere(page);
    await expect.poll(() => sidebarWidth(page)).toBe(64);
    await expect(page.getByRole("region", { name: "Open issue" })).toHaveCount(0);
    await settled(page);
    await shot(page, "android-portrait-list");
    await openFirst(page);
    await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
    await expect(page.getByRole("group", { name: "Properties" })).toBeVisible();
    await settled(page);
    await shot(page, "android-portrait-issue");
    await page.getByRole("button", { name: "Back to the list" }).click();
    await expect(page.locator("[data-issue-row]").first()).toBeVisible();
    await expect(page).not.toHaveURL(/[?&]issue=/);
  });
});

test.describe("a 1366 laptop", () => {
  // A Chromebook reports its trackpad, a fine pointer, even with a touchscreen. Chromium's touch
  // emulation reports a coarse one, so the laptop here has no touch: it checks the width alone
  // does not make a tablet.
  test.use({ viewport: { width: 1366, height: 768 } });

  test("stays a desktop", async ({ page }) => {
    await signInHere(page);
    await expect(page.locator("html")).toHaveAttribute("data-form", "desktop");
    await expect.poll(() => sidebarWidth(page)).toBeGreaterThan(200);
    await page.locator("[data-issue-row]").first().getByRole("link").first().click();
    await expect(page).toHaveURL(/\/demo\/issue\//);
  });
});
