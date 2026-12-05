/**
 * How many requests each thing a person does costs (`perf/web-budgets.json`, "requests").
 *
 * Counts what the page asks of `/api/web` on the demo workspace and fails when a scenario asks
 * for more than its budget. Lower a number when a change saves a request. The table of what was
 * counted is printed and written to `screens/budgets.md`.
 */
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { expect } from "@playwright/test";
import { hide, send, signIn, test, unique, watch, workspace } from "./support";

const budgets: Record<string, number> = JSON.parse(
  readFileSync(new URL("../../../perf/web-budgets.json", import.meta.url), "utf8"),
).requests;

/** Past the time a query counts as fresh while nothing says otherwise. */
const STALE_MS = 31_000;

test("each scenario stays within its request budget", async ({ page, context }) => {
  test.setTimeout(120_000);
  // The page's clock is moved on instead of waited for: its timers fire as they would.
  await page.clock.install();
  await signIn(page);
  const { ws, team, directory } = await workspace(page);
  const mine = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Counted"),
    assignee_id: directory.me.user_id,
    priority: 1,
  });
  const counted: { scenario: string; requests: string[] }[] = [];
  const net = watch(page);
  const measure = async (scenario: string, act: () => Promise<unknown>, quietMs?: number) => {
    net.take();
    await act();
    await net.quiet(quietMs);
    counted.push({ scenario, requests: net.take() });
  };
  const title = page.getByRole("textbox", { name: "Title" });
  const row = () => page.getByRole("link", { name: new RegExp(mine.title) }).first();

  await measure("cold load of My issues", async () => {
    await page.goto("/demo/my-issues");
    await expect(row()).toBeVisible();
  });
  await measure("opening an issue", async () => {
    await row().click();
    await expect(title).toHaveValue(mine.title);
  });
  const rail = page.getByRole("complementary", { name: "Properties" });
  await measure("changing a status", async () => {
    await rail.getByRole("button", { name: /^Status:/ }).click();
    await page.getByRole("option", { name: "In Progress" }).click();
    await expect(rail.getByRole("button", { name: "Status: In Progress" })).toBeVisible();
  });
  await measure("a title changed by someone else", async () => {
    await send(page, "PATCH", `/workspaces/${ws}/issues/${mine.id}`, {
      title: `${mine.title} again`,
    });
    await expect(title).toHaveValue(`${mine.title} again`);
  });
  mine.title = `${mine.title} again`;

  await page.clock.fastForward(STALE_MS);
  await measure("returning to the tab", async () => {
    await hide(page, true);
    await hide(page, false);
  });
  await measure("going back to My issues", async () => {
    await page.getByRole("link", { name: "My issues" }).click();
    await expect(row()).toBeVisible();
  });
  await row().click();
  await expect(title).toHaveValue(mine.title);
  await net.quiet();

  await measure("60 s idle on an issue", () => page.clock.runFor(60_000), 0);

  await measure("reconnecting the event stream", async () => {
    // Offline for a moment, with one change made meanwhile.
    await context.setOffline(true);
    await send(page, "PATCH", `/workspaces/${ws}/issues/${mine.id}`, { priority: 3 });
    await page.waitForTimeout(1000);
    await context.setOffline(false);
    await expect(rail.getByRole("button", { name: "Priority: Medium" })).toBeVisible({
      timeout: 30_000,
    });
  });

  const table = [
    "| scenario | requests | budget | what |",
    "|---|---|---|---|",
    ...counted.map(({ scenario, requests }) => {
      const what = [...new Set(requests)]
        .map((r) => {
          const times = requests.filter((other) => other === r).length;
          return times > 1 ? `${r} ×${times}` : r;
        })
        .join(", ");
      return `| ${scenario} | ${requests.length} | ${budgets[scenario]} | ${what} |`;
    }),
  ].join("\n");
  mkdirSync("screens", { recursive: true });
  writeFileSync("screens/budgets.md", `${table}\n`);
  console.log(table);

  for (const { scenario, requests } of counted) {
    expect.soft(requests.length, scenario).toBeLessThanOrEqual(budgets[scenario] ?? 0);
  }
});
