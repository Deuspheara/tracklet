import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test("two people see each other on an issue", async ({ page, browser }) => {
  await signIn(page);
  const { ws, team, directory } = await workspace(page);
  // Someone else of the same team, so that they may read the issue.
  const them = directory.users.find(
    (u: { id: string; is_agent: boolean }) =>
      !u.is_agent && u.id !== directory.me.user_id && team.member_ids.includes(u.id),
  );
  const name = them.name.split(" ")[0];
  const one = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Together"),
  });
  await page.goto(`/demo/issue/${one.identifier}`);
  await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();

  const second = await browser.newContext();
  const other = await second.newPage();
  await signIn(other, them.email);
  await other.goto(`/demo/issue/${one.identifier}`);
  await expect(other.getByRole("textbox", { name: "Title" })).toBeVisible();

  const here = page.getByRole("list", { name: "Also here" });
  await expect(here).toContainText(name);
  await other.getByRole("textbox", { name: "Description" }).click();
  await other.keyboard.type("Looking now", { delay: 40 });
  await expect(here).toContainText("is typing");
  await expect(here).not.toContainText("is typing", { timeout: 10_000 });
  // Nobody is told of themselves.
  await expect(other.getByRole("list", { name: "Also here" })).not.toContainText(name);

  await other.getByRole("link", { name: "My issues" }).click();
  await expect(here).toHaveCount(0);

  // Whoever comes back hears of those there at once, not at their next heartbeat.
  // Also when the page's event stream is slow to start: the answers must not be sent before it.
  await other.route("**/events", async (route) => {
    await new Promise((done) => setTimeout(done, 1000));
    await route.continue();
  });
  await other.goto(`/demo/issue/${one.identifier}`);
  await expect(here).toContainText(name);
  await expect(other.getByRole("list", { name: "Also here" })).toBeVisible({ timeout: 5000 });
  // A page that is closed says it has left.
  await other.close({ runBeforeUnload: true });
  await expect(here).toHaveCount(0, { timeout: 10_000 });
  await second.close();
});
