/**
 * Nothing is read again that the page already has: after a change of one's own, after someone
 * else's, on coming back to a tab or a screen, and after the event stream was away.
 */
import { expect, type Page } from "@playwright/test";
import { relay } from "./relay";
import { hide, send, signIn, test, unique, watch, workspace } from "./support";

/** Past the time a read counts as fresh while no stream says otherwise. */
const STALE_MS = 31_000;

async function mine(page: Page) {
  const { ws, team, directory } = await workspace(page);
  const issue = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Fresh"),
    assignee_id: directory.me.user_id,
    priority: 1,
  });
  return { ws, team, issue };
}

const reads = (requests: string[]) => requests.filter((r) => r.startsWith("GET "));
const twice = (requests: string[]) => requests.filter((r, at) => requests.indexOf(r) !== at);

test("one change of your own is read at most once by each query shown", async ({ page }) => {
  await signIn(page);
  const { issue } = await mine(page);
  const net = watch(page, { full: true });
  await page.goto(`/demo/issue/${issue.identifier}`);
  const rail = page.getByRole("complementary", { name: "Properties" });
  await expect(rail.getByRole("button", { name: /^Status:/ })).toBeVisible();
  await net.quiet();

  net.take();
  await rail.getByRole("button", { name: /^Status:/ }).click();
  await page.getByRole("option", { name: "In Progress" }).click();
  await expect(page.getByText("moved from Todo to In Progress")).toBeVisible();
  await net.quiet();
  const after = reads(net.take());
  expect(twice(after), after.join("\n")).toEqual([]);

  // A comment's answer is the page itself: nothing of the page is read for it.
  await page.getByRole("textbox", { name: "Leave a comment" }).click();
  await page.keyboard.type("Said once");
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.getByText("Said once")).toBeVisible();
  await net.quiet();
  const commented = reads(net.take());
  expect(
    commented.filter((r) => r.includes("/issues/")),
    commented.join("\n"),
  ).toEqual([]);
  expect(twice(commented), commented.join("\n")).toEqual([]);
});

test("a title changed by someone else costs one small request for each screen", async ({
  page,
}) => {
  await signIn(page);
  const { ws, team } = await workspace(page);
  const net = watch(page, { full: true });
  await page.goto("/demo/team/ENG");
  await expect(page.getByRole("button", { name: /^In Progress \d+/ })).toBeVisible();
  // Scroll until the list holds more than one page.
  const second = page.waitForResponse((r) => r.url().includes("cursor="));
  const list = page.locator("main .overflow-y-auto").last();
  await expect
    .poll(async () => {
      await list.evaluate((el) => el.scrollBy(0, 4000));
      return list.evaluate((el) => el.scrollTop);
    })
    .toBeGreaterThan(4000);
  await second;
  await list.evaluate((el) => el.scrollTo(0, 0));
  await net.quiet();

  const first = await (
    await page.request.get(`/api/web/workspaces/${ws}/issues?team=${team.id}&limit=5`)
  ).json();
  const shown = first.items[0];
  await expect(page.getByText(shown.title).first()).toBeVisible();
  net.take();
  const title = unique("Renamed elsewhere");
  await send(page, "PATCH", `/workspaces/${ws}/issues/${shown.id}`, { title });
  await expect(page.getByText(title)).toBeVisible();
  await net.quiet();
  const asked = reads(net.take());
  expect(asked, asked.join("\n")).toHaveLength(1);
  expect(asked[0]).toContain(`ids=${shown.id}`);

  // Its page, opened: one request for the next change, for that issue alone.
  await page.getByText(title).click();
  const box = page.getByRole("textbox", { name: "Title" });
  await expect(box).toHaveValue(title);
  await net.quiet();
  net.take();
  await send(page, "PATCH", `/workspaces/${ws}/issues/${shown.id}`, { title: `${title}, again` });
  await expect(box).toHaveValue(`${title}, again`);
  await net.quiet();
  const opened = reads(net.take());
  expect(
    opened.filter((r) => r.includes("/issues/")),
    opened.join("\n"),
  ).toHaveLength(1);
  // The list behind it takes the same rows.
  expect(opened.length, opened.join("\n")).toBeLessThanOrEqual(2);
});

test("coming back asks nothing, and what changed while the stream was away appears", async ({
  browser,
  baseURL,
}) => {
  test.setTimeout(120_000);
  const through = await relay(baseURL ?? "");
  const context = await browser.newContext({ baseURL: through.url });
  const page = await context.newPage();
  // The page's clock is moved on instead of waited for: its timers fire as they would.
  await page.clock.install();
  await signIn(page);
  const { ws, issue } = await mine(page);
  const net = watch(page, { full: true });
  await page.goto("/demo/my-issues");
  const row = () => page.getByRole("link", { name: new RegExp(issue.title) }).first();
  await row().click();
  await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
  await page.getByRole("link", { name: "My issues" }).click();
  await expect(row()).toBeVisible();
  await net.quiet();

  await page.clock.fastForward(STALE_MS);
  net.take();
  await hide(page, true);
  await hide(page, false);
  await row().click();
  await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
  await page.getByRole("link", { name: "My issues" }).click();
  await expect(row()).toBeVisible();
  await net.quiet();
  expect(reads(net.take())).toEqual([]);

  through.cut();
  const title = unique("Changed while away");
  await send(page, "PATCH", `/workspaces/${ws}/issues/${issue.id}`, { title });
  await page.waitForTimeout(1000);
  await expect(page.getByText(title)).toHaveCount(0);
  net.take();
  through.restore();
  await expect(page.getByText(title)).toBeVisible({ timeout: 30_000 });
  await net.quiet();
  // The stream resumed where it was, so only what changed was read.
  expect(through.resumedFrom.at(-1)).toMatch(/^\d+$/);
  const asked = reads(net.take()).filter((r) => !r.endsWith("/events"));
  expect(asked, asked.join("\n")).toHaveLength(1);
  expect(asked[0]).toContain(`ids=${issue.id}`);
  await context.close();
  await through.close();
});
