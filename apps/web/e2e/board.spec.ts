import { expect } from "@playwright/test";
import { send, showAsBoard, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a card is dragged to another status on the board", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Draggable"),
    priority: 1,
  });
  await page.goto("/demo/team/ENG");
  await showAsBoard(page);
  await expect(page).toHaveURL(/board/);
  const todo = page.getByRole("region", { name: "Todo" });
  const progress = page.getByRole("region", { name: "In Progress" });
  const card = todo.getByRole("article", { name: new RegExp(made.identifier) });
  await expect(card).toBeVisible();
  await card.dragTo(progress.getByRole("heading"));
  await expect(progress.getByRole("article", { name: new RegExp(made.identifier) })).toBeVisible();
  await page.screenshot({ path: "screens/board-dark.png" });
  await page.reload();
  await expect(
    page
      .getByRole("region", { name: "In Progress" })
      .getByRole("article", { name: new RegExp(made.identifier) }),
  ).toBeVisible();
});

test("several issues are changed, deleted and brought back together", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Bulk");
  // The newest issues of the first group, so their rows are on screen.
  const started = team.states.find((state: { name: string }) => state.name === "In Progress");
  const made = [];
  for (const n of [1, 2]) {
    made.push(
      await send(page, "POST", `/workspaces/${ws}/issues`, {
        team_id: team.id,
        title: `${tag} ${n}`,
        priority: 1,
        state_id: started?.id,
      }),
    );
  }
  const newest = encodeURIComponent(JSON.stringify({ ordering: "Created" }));
  await page.goto(`/demo/team/ENG?display=${newest}`);
  const [one, two] = made;
  await page.getByRole("checkbox", { name: `Select ${one.identifier}` }).check();
  await page.getByRole("checkbox", { name: `Select ${two.identifier}` }).check();
  const bar = page.getByRole("toolbar", { name: "Selected issues" });
  await expect(bar).toContainText("2 selected");
  await page.screenshot({ path: "screens/bulk-dark.png" });
  await bar.getByRole("button", { name: "Priority" }).click();
  await page.getByRole("option", { name: "Low" }).click();
  for (const issue of made) {
    await expect
      .poll(async () => {
        const url = `/api/web/workspaces/${ws}/issues/${issue.id}`;
        return (await (await page.request.get(url)).json()).issue.priority;
      })
      .toBe(4);
  }

  // The right-click menu acts on the ticked rows.
  await page.getByRole("link", { name: `${tag} 1` }).click({ button: "right" });
  await expect(page.getByText("2 issues selected")).toBeVisible();
  await page.getByRole("menuitem", { name: "Delete…" }).click();
  await expect(page.getByRole("link", { name: `${tag} 1` })).toHaveCount(0);
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("link", { name: `${tag} 2` })).toBeVisible();
});

test("cards are reached and moved by keys, and keep their order", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Stacked");
  const state = (name: string) => team.states.find((s: { name: string }) => s.name === name);
  const made = [];
  for (const n of [1, 2, 3]) {
    made.push(
      await send(page, "POST", `/workspaces/${ws}/issues`, {
        team_id: team.id,
        title: `${tag} ${n}`,
        state_id: state("Todo")?.id,
      }),
    );
  }
  const words = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  const manual = encodeURIComponent(JSON.stringify({ ordering: "Manual", board: true }));
  await page.goto(`/demo/team/ENG?filter=${words}&display=${manual}`);
  const todo = page.getByRole("region", { name: "Todo" });
  const cards = todo.getByRole("article");
  const order = () =>
    cards.evaluateAll((all) => all.map((a) => a.getAttribute("aria-label")?.split(" ").at(-1)));
  await expect(cards).toHaveCount(3);
  // The newest stands first.
  await expect.poll(order).toEqual(["3", "2", "1"]);

  // J takes the first card; Shift and the arrows carry it down, then across.
  await page.keyboard.press("j");
  await expect(cards.first()).toHaveAttribute("data-active");
  await page.keyboard.press("Shift+ArrowDown");
  await expect.poll(order).toEqual(["2", "3", "1"]);
  await page.keyboard.press("Shift+ArrowRight");
  await expect(page.getByRole("region", { name: "In Progress" }).getByRole("article")).toHaveCount(
    1,
  );

  // Dragged above the other, a card stays there. The request for the new place is waited for on
  // its own: a failure then says whether the drop was lost or the order came out wrong.
  const ranked = page.waitForRequest((request) => request.url().endsWith("/rank"), {
    timeout: 5_000,
  });
  await cards.filter({ hasText: `${tag} 1` }).dragTo(cards.first(), {
    targetPosition: { x: 40, y: 6 },
  });
  const rank = await (await ranked).response();
  expect(rank?.status()).toBe(204);
  await expect.poll(order).toEqual(["1", "2"]);
  await page.reload();
  await expect.poll(order).toEqual(["1", "2"]);
  expect(made).toHaveLength(3);
});
