/**
 * Every screen in both themes and on a phone, as pictures in `test-results/screens` to compare
 * with the desktop captures in `target/captures`. The pictures are compared by hand: they are
 * taken every night (`@nightly`), not on pull requests.
 */
import { expect, type Page } from "@playwright/test";
import { signIn, test, workspace } from "./support";

const shot = (page: Page, name: string) =>
  page.screenshot({ path: `screens/${name}.png`, animations: "disabled" });

async function settled(page: Page) {
  await page.waitForLoadState("domcontentloaded");
  await expect(page.getByRole("status", { name: /Loading/ })).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready);
}

for (const theme of ["dark", "light"] as const) {
  test(`screens in ${theme}`, { tag: "@nightly" }, async ({ page }) => {
    await page.addInitScript((t) => localStorage.setItem("tracklet.theme", t), theme);
    await page.goto("/sign-in");
    await expect(page.getByLabel("Email address")).toBeVisible();
    await shot(page, `sign-in-${theme}`);
    await signIn(page);
    const { ws, directory } = await workspace(page);

    await page.goto("/demo/team/ENG");
    await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
    await settled(page);
    await shot(page, `team-${theme}`);

    await page
      .getByRole("button", { name: /^Status of ENG-/ })
      .nth(1)
      .click();
    await shot(page, `picker-${theme}`);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    await page.keyboard.press("c");
    await expect(page.getByLabel("Issue title")).toBeVisible();
    await shot(page, `create-${theme}`);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    await page.keyboard.press("ControlOrMeta+k");
    await shot(page, `palette-${theme}`);
    await page.keyboard.press("Escape");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    // An issue with a conversation.
    const page1 = await (
      await page.request.get(`/api/web/workspaces/${ws}/issues?q=seeded&limit=50`)
    ).json();
    const any = page1.items[0] ?? { identifier: "ENG-1" };
    await page.goto(`/demo/issue/${any.identifier}`);
    await page.getByRole("textbox", { name: "Title" }).waitFor();
    await settled(page);
    await shot(page, `issue-${theme}`);

    for (const path of ["my-issues", "projects", "members", "inbox"]) {
      await page.goto(`/demo/${path}`);
      await expect(page.getByRole("heading", { level: 1 }).first()).toBeVisible();
      await page.waitForLoadState("load");
      await expect(page.locator("main")).not.toBeEmpty();
      await page.waitForTimeout(400);
      await shot(page, `${path}-${theme}`);
    }
    expect(directory.teams.length).toBeGreaterThan(0);
  });
}

test("screens on a phone", { tag: "@nightly" }, async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill("ada0@demo.test");
  await page.getByRole("button", { name: /development server/ }).click();
  await expect(page.getByRole("heading", { name: "My issues" })).toBeVisible();
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  await shot(page, "phone-team");
  await page.getByRole("button", { name: "Toggle sidebar" }).click();
  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();
  await shot(page, "phone-sidebar");
  // Its name carries the unread count, when there is one.
  await page.getByRole("link", { name: /^Inbox/ }).click();
  await expect(page.getByRole("navigation", { name: "Main" })).toHaveCount(0);
  // The inbox has its own way back to the sidebar.
  await page.getByRole("button", { name: "Toggle sidebar" }).click();
  await page.getByRole("link", { name: "My issues" }).click();
  await page.goto("/demo/issue/ENG-1");
  await page.getByRole("textbox", { name: "Title" }).waitFor();
  await shot(page, "phone-issue");
  // Nothing sticks out sideways.
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
});

test("the sidebar is resized and stays so", async ({ page }) => {
  await signIn(page);
  await page.goto("/demo/my-issues");
  const edge = page.getByRole("separator", { name: "Sidebar width" });
  const nav = page.getByRole("navigation", { name: "Main" });
  const width = async () => Math.round((await nav.boundingBox())?.width ?? 0);
  await expect.poll(width).toBe(244);
  const at = await edge.boundingBox();
  if (!at) throw new Error("no edge");
  await page.mouse.move(at.x + at.width / 2, 300);
  await page.mouse.down();
  await page.mouse.move(320, 300, { steps: 4 });
  await page.mouse.up();
  await expect.poll(width).toBe(320);
  await edge.press("ArrowLeft");
  await expect.poll(width).toBe(312);
  await page.reload();
  await expect.poll(width).toBe(312);
  await edge.dblclick();
  await expect.poll(width).toBe(244);
});
