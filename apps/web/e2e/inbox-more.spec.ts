import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test("the inbox splits by priority and snoozes; my issues shows what happened", async ({
  page,
}) => {
  await signIn(page);
  const { ws, team, directory } = await workspace(page);
  const tag = unique("Noticed");
  // Someone else assigns an issue to the second person, who then reads their inbox.
  const other = directory.users.find((u: { email: string }) => u.email === "grace2@demo.test");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
  });
  await send(page, "PATCH", `/workspaces/${ws}/issues/${made.id}`, { assignee_id: other.id });

  await page.goto("/demo/my-issues?tab=activity");
  await expect(page.getByRole("list", { name: "Activity" })).toContainText(tag);
  await page.goto("/demo/my-issues?tab=subscribed");
  await expect(page.getByRole("main").getByRole("checkbox").first()).toBeAttached();

  await page.context().clearCookies();
  await signIn(page, other.email);
  await page.goto("/demo/inbox");
  const row = page.getByRole("listitem").filter({ hasText: tag });
  await expect(row).toBeVisible();
  await page.getByRole("button", { name: "Other" }).click();
  await expect(row).toHaveCount(0);
  await page.getByRole("button", { name: "Priority" }).click();
  await expect(row).toBeVisible();

  await row.hover();
  await row.getByRole("button", { name: "Snooze notification" }).click();
  await page.getByRole("menuitem", { name: "Tomorrow" }).click();
  await expect(row).toHaveCount(0);
  await page.getByRole("button", { name: "Inbox options" }).click();
  await page.getByRole("switch", { name: "Show snoozed" }).click();
  await page.keyboard.press("Escape");
  await expect(row).toContainText("Snoozed until");
  await page.screenshot({ path: "screens/inbox-snoozed-dark.png" });
  await row.hover();
  await row.getByRole("button", { name: "Snooze notification" }).click();
  await page.getByRole("menuitem", { name: "Bring back now" }).click();
  await expect(row).not.toContainText("Snoozed until");

  // J opens the first notification; then it is marked, put off and deleted by keys.
  await page.reload();
  await expect(row).toBeVisible();
  // F filters by what happened; the chip clears it.
  await page.keyboard.press("f");
  await page.getByRole("option", { name: "Notification type" }).click();
  await page.getByRole("option", { name: /Mentions/ }).click();
  await expect(row).toHaveCount(0);
  await page.getByRole("button", { name: "Remove the notification type filter" }).click();
  await expect(row).toBeVisible();

  await page.keyboard.press("j");
  await expect(page).toHaveURL(/item=/);
  await expect(row.getByRole("img", { name: "Unread" })).toHaveCount(0);
  await page.keyboard.press("Shift+U");
  await expect(row.getByRole("img", { name: "Unread" })).toBeVisible();
  await page.keyboard.press("h");
  await expect(page.getByRole("menuitem", { name: "Tomorrow" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("menuitem")).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+Backspace");
  await expect(row).toHaveCount(0);
  await expect(page).not.toHaveURL(/item=/);
});
