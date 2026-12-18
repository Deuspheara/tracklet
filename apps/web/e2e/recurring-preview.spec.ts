import { expect, type Page } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

const today = () => Math.floor(Date.now() / 86_400_000);
const date = (day: number) => new Date(day * 86_400_000).toISOString().slice(0, 10);

const stored = async (page: Page, ws: string) =>
  send(page, "GET", `/workspaces/${ws}/records/recurring_issue`);

const previewed = (page: Page) =>
  page.waitForResponse((r) => r.url().endsWith("/recurring/preview"));

/** The automations page with one repeating issue of its own, filed today. */
async function savedRule(page: Page) {
  const { ws, team } = await workspace(page);
  const title = unique("Rotate the keys");
  await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title,
    repeat: { unit: 1, every: 2 },
  });
  await page.goto("/demo/settings/automations?team=ENG");
  return { title };
}

test.describe("in English", () => {
  test.beforeEach(async ({ page }) => {
    await signIn(page);
  });

  test("a repeat being typed can be tried before the issue is saved", async ({ page }) => {
    const { ws, team } = await workspace(page);
    const before = await stored(page, ws);
    await page.goto("/demo/team/ENG");
    await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
    await page.keyboard.press("c");
    const dialog = page.getByRole("dialog").first();
    const due = today() + 10;
    await dialog.getByRole("button", { name: "Due date" }).click();
    await page.getByLabel("Due on").fill(date(due));
    await page.keyboard.press("Escape");
    await dialog.getByRole("button", { name: "Repeat" }).click();
    await page.getByLabel("Repeats").selectOption({ label: "By the week" });
    await page.getByRole("button", { name: "Try without changing anything" }).click();
    // Nothing to name the next issue after yet.
    await expect(page.getByRole("button", { name: "Preview" })).toBeDisabled();
    await expect(page.getByText("An issue needs a title")).toBeVisible();
    await page.keyboard.press("Escape");
    // Gone, not only closing: what was open would otherwise still be.
    await expect(page.getByLabel("Repeats")).toHaveCount(0);

    await dialog.getByLabel("Issue title").fill("Water the plants");
    await dialog.getByRole("button", { name: "Repeat" }).click();
    await page.getByRole("button", { name: "Try without changing anything" }).click();
    const asked = previewed(page);
    await page.getByRole("button", { name: "Preview" }).click();
    const answer = await asked;
    expect(answer.url()).toContain(`/teams/${team.id}/`);
    expect(answer.request().postDataJSON()).toEqual({
      title: "Water the plants",
      unit: 1,
      every: 1,
      anchor: due,
      last_due: due,
    });
    expect((await answer.json()).next.due_on).toBe(due + 7);
    await expect(page.getByText("Next issue: Water the plants")).toBeVisible();
    await expect(page.getByText(/^Engineering · created on .+, due .+$/)).toBeVisible();
    expect(await stored(page, ws)).toEqual(before);

    // An answer does not stay beside values it was not asked for.
    await page.getByLabel("Every", { exact: true }).fill("2");
    await expect(page.getByText(/^Next issue:/)).toHaveCount(0);
  });

  test("a saved rule is tried with its own values", async ({ page }) => {
    const { ws, team, directory } = await workspace(page);
    // A series that has moved on: its first day and its latest due date differ.
    const rule = {
      title: unique("Rotate the keys"),
      unit: 1,
      every: 2,
      anchor: today() - 28,
      // Filed up to today, so the server leaves it alone while the test reads it.
      last_due: today(),
    };
    await send(page, "POST", `/workspaces/${ws}/records`, {
      writes: [
        {
          action: "insert",
          model: "recurring_issue",
          fields: { ...rule, team_id: team.id, creator_id: directory.me.user_id },
        },
      ],
    });
    await page.goto("/demo/settings/automations?team=ENG");
    const before = await stored(page, ws);
    await page
      .getByRole("button", { name: `Try without changing anything: ${rule.title}` })
      .click();
    const asked = previewed(page);
    await page.getByRole("button", { name: "Preview" }).click();
    const answer = await asked;
    expect(answer.request().postDataJSON()).toEqual(rule);
    await expect(page.getByText(`Next issue: ${rule.title}`)).toBeVisible();
    expect(await stored(page, ws)).toEqual(before);
  });

  test("with no due date the series starts today, and a short screen still reaches the answer", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 568, height: 320 });
    await page.goto("/demo/team/ENG");
    await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
    await page.keyboard.press("c");
    const dialog = page.getByRole("dialog").first();
    await dialog.getByLabel("Issue title").fill("  Water the plants  ");
    await dialog.getByRole("button", { name: "Repeat" }).click();
    await page.getByLabel("Repeats").selectOption({ label: "By the day" });
    await page.getByRole("button", { name: "Try without changing anything" }).click();
    const asked = previewed(page);
    await page.getByRole("button", { name: "Preview" }).click();
    expect((await asked).request().postDataJSON()).toEqual({
      title: "Water the plants",
      unit: 0,
      every: 1,
      anchor: today(),
      last_due: today(),
    });
    const last = page.getByText(/not the notifications or webhooks/);
    await expect(last).toBeAttached();
    // The popover keeps to the screen and scrolls inside: nothing of it is past an edge.
    const popover = page
      .getByRole("dialog")
      .filter({ has: page.getByLabel("Repeats") })
      .last();
    await expect
      .poll(async () => {
        const box = await popover.boundingBox();
        return box !== null && box.y >= 0 && box.y + box.height <= 320;
      })
      .toBe(true);
    await last.scrollIntoViewIfNeeded();
    await expect(last).toBeInViewport({ ratio: 1 });
  });
});

test.describe("in French", () => {
  test.use({ locale: "fr-FR" });

  test("the try says it is loading, that nothing would be filed, or why it failed", async ({
    page,
  }) => {
    // `signIn` reads the English page.
    await page.goto("/sign-in");
    await page.locator('input[type="email"]').fill("ada0@demo.test");
    await page.getByRole("button", { name: /développement|development/i }).click();
    await expect(page.getByRole("navigation").first()).toBeVisible();

    let release = () => {};
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    let calls = 0;
    await page.route("**/recurring/preview", async (route) => {
      calls += 1;
      if (calls > 1) {
        await route.fulfill({ status: 400, json: { error: "a recurring issue needs a title" } });
        return;
      }
      await held;
      await route.fulfill({ json: { next: null } });
    });
    const { title } = await savedRule(page);
    await page.getByRole("button", { name: `Essayer sans rien changer : ${title}` }).click();
    const run = page.getByRole("button", { name: "Voir l’aperçu" });
    // Screen readers only announce what appears inside a region that was already there.
    const announced = page
      .getByRole("region", { name: "Tickets récurrents" })
      .locator('[aria-live="polite"]');
    await expect(announced).toHaveCSS("display", "flex");
    await run.click();
    const pending = page.getByRole("button", { name: "Chargement..." });
    await expect(pending).toHaveAttribute("aria-disabled", "true");
    await expect(pending).toHaveCSS("opacity", "0.4");
    release();
    await expect(announced).toContainText("Rien ne serait créé");

    await run.click();
    await expect(announced).not.toContainText("Rien ne serait créé");
    await expect(announced).toContainText("Il faut un titre");
    // Said once, beside the button, not again as a toast.
    await expect(page.locator("[data-sonner-toast]")).toHaveCount(0);
  });
});
