import { expect, type Page } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

/** The record listings asked for while `act` runs and the screen settles. */
async function listings(page: Page, act: () => Promise<unknown>) {
  const asked: string[] = [];
  const hear = (request: { method(): string; url(): string }) => {
    const url = new URL(request.url());
    if (request.method() === "GET" && url.pathname.includes("/records")) {
      asked.push(url.searchParams.get("of") ?? url.pathname.split("/records/")[1] ?? "");
    }
  };
  page.on("request", hear);
  await act();
  await page.waitForLoadState("networkidle").catch(() => {});
  await page.waitForTimeout(500);
  page.off("request", hear);
  return asked;
}

test("a screen asks for the records it shows in one request", async ({ page }) => {
  await signIn(page);
  await page.goto("/demo/settings/teams");
  const main = page.getByRole("main");
  await expect(main.getByRole("link", { name: /Engineering/ })).toBeVisible();
  await page.waitForTimeout(500);

  const workflow = await listings(page, async () => {
    await main.getByRole("link", { name: /Engineering/ }).click();
    await expect(main.getByText("Triage").first()).toBeVisible();
  });
  expect(workflow).toHaveLength(1);
  expect(workflow[0]).toContain("workflow_state:team_id:");

  // The initiatives, then one of them.
  const { ws } = await workspace(page);
  const name = unique("Batched");
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [{ action: "insert", model: "initiative", fields: { name } }],
  });
  await page.goto("/demo/my-issues");
  const sidebar = page.getByRole("navigation", { name: "Main" });
  await expect(sidebar.getByRole("link", { name: "Initiatives" })).toBeVisible();
  await page.waitForTimeout(500);
  const list = await listings(page, async () => {
    await sidebar.getByRole("link", { name: "Initiatives" }).click();
    await expect(main.getByRole("link", { name: new RegExp(name) })).toBeVisible();
  });
  expect(list).toHaveLength(1);
  const one = await listings(page, async () => {
    await main.getByRole("link", { name: new RegExp(name) }).click();
    await expect(main.getByRole("heading", { name })).toBeVisible();
  });
  expect(one.length).toBeLessThanOrEqual(1);
});
