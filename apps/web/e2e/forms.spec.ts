/**
 * The desktop and phone web, pixel for pixel, against another build: the tablet work must not
 * move a single one. `scripts/forms-diff.sh` takes the pictures on `origin/main` first
 * (`--update-snapshots`), then compares this branch with them. The pictures are not committed;
 * the file is skipped in a plain `bun run e2e`, which has nothing to compare with.
 */
import { expect, type Page } from "@playwright/test";
import { test } from "./support";

test.skip(!process.env.TRACKLET_FORMS_DIFF, "run by scripts/forms-diff.sh");

/** A fixed now, so that "2 days ago" reads the same in both builds. */
const NOW = new Date("2026-12-01T10:00:00Z");

const FORMS = [
  { name: "desktop", viewport: { width: 1440, height: 900 }, touch: false },
  { name: "laptop", viewport: { width: 1366, height: 768 }, touch: false },
  { name: "phone", viewport: { width: 390, height: 844 }, touch: true },
] as const;

async function same(page: Page, name: string) {
  await page.waitForLoadState("load");
  await expect(page.getByRole("status", { name: /Loading/ })).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready);
  await expect(page).toHaveScreenshot(`${name}.png`, { maxDiffPixels: 0, animations: "disabled" });
}

for (const form of FORMS) {
  test.describe(form.name, () => {
    test.use({ viewport: form.viewport, hasTouch: form.touch, isMobile: form.touch });

    test(`${form.name} screens are unchanged`, async ({ page }) => {
      await page.clock.setFixedTime(NOW);
      await page.goto("/sign-in");
      await page.getByLabel("Email address").fill("ada0@demo.test");
      await page.getByRole("button", { name: /development server/ }).click();
      await expect(page.getByRole("heading", { name: "My issues" })).toBeVisible();
      await same(page, `${form.name}-my-issues`);

      await page.goto("/demo/team/ENG");
      await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
      await same(page, `${form.name}-team`);

      await page.goto("/demo/issue/ENG-1");
      await page.getByRole("textbox", { name: "Title" }).waitFor();
      await same(page, `${form.name}-issue`);

      await page.goto("/demo/inbox");
      await expect(page.getByRole("heading", { name: "Inbox" })).toBeVisible();
      await same(page, `${form.name}-inbox`);

      await page.goto("/demo/projects");
      await expect(page.getByRole("heading", { name: "Projects" })).toBeVisible();
      await same(page, `${form.name}-projects`);

      await page.goto("/demo/my-issues");
      await expect(page.getByRole("heading", { name: "My issues" })).toBeVisible();
      await page.keyboard.press("ControlOrMeta+k");
      await expect(page.getByRole("dialog")).toBeVisible();
      await same(page, `${form.name}-palette`);
    });
  });
}
