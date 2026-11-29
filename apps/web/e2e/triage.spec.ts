import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("queued issues are put off, accepted and declined", async ({ page }) => {
  const { ws, directory } = await workspace(page);
  // A team of its own: triage hides what waits from every other list.
  const team = directory.teams.find((t: { key: string }) => t.key === "DES");
  const tag = unique("Triaged");
  const made = [];
  for (const name of ["one", "two", "three"]) {
    made.push(
      await send(page, "POST", `/workspaces/${ws}/issues`, {
        team_id: team.id,
        title: `${tag} ${name}`,
      }),
    );
  }
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [
      { action: "put", model: "team_triage", fields: { team_id: team.id, enabled: true } },
      ...made.map((issue) => ({
        action: "put",
        model: "issue_triage",
        fields: { team_id: team.id, issue_id: issue.id },
      })),
    ],
  });

  await page.goto("/demo/my-issues");
  const queue = page
    .getByRole("navigation", { name: "Main" })
    .getByRole("link", { name: /^Triage/ });
  const waiting = async () => {
    const held = await page.request.get(`/api/web/workspaces/${ws}/teams/${team.id}/triage`);
    return (await held.json()).waiting.length as number;
  };
  const before = await waiting();
  await expect(queue).toHaveText(`Triage${before}`);
  await queue.click();
  const row = (name: string) => page.getByRole("listitem", { name: new RegExp(`${tag} ${name}`) });
  await expect(row("one")).toBeVisible();

  await row("one").getByRole("button", { name: "Snooze" }).click();
  await page.getByRole("menuitem", { name: "1 week" }).click();
  await expect(row("one")).toHaveCount(0);
  // What is put off is no longer counted beside the queue.
  await expect(queue).toHaveText(`Triage${before - 1}`);
  await page.getByRole("button", { name: /Show \d+ snoozed/ }).click();
  await expect(row("one")).toContainText("Snoozed until");

  await row("two").getByRole("button", { name: "Accept" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Comment").fill("Taking this");
  await page.screenshot({ path: "screens/triage-dark.png" });
  await dialog.getByRole("button", { name: "Accept" }).click();
  await expect(row("two")).toHaveCount(0);

  await row("three").getByRole("button", { name: "Mark duplicate" }).click();
  const search = page.getByRole("dialog", { name: "Duplicate of" });
  await search.getByRole("combobox").fill(`${tag} two`);
  await search.getByRole("option", { name: new RegExp(`${tag} two`) }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Mark duplicate" }).click();
  await expect(row("three")).toHaveCount(0);

  await row("two").waitFor({ state: "detached" });
  await page.goto(`/demo/issue/${made[1].identifier}`);
  await expect(page.getByText("Taking this")).toBeVisible();

  // Archived, then found again in the team's archive.
  await page.getByRole("button", { name: "Issue actions" }).click();
  await page.getByRole("menuitem", { name: "Archive", exact: true }).click();
  await expect(page.getByText("Issue archived")).toBeVisible();
  await page.goto("/demo/team/DES");
  await page.getByRole("link", { name: "Archive" }).click();
  await page.getByRole("button", { name: `Restore ${made[1].identifier}` }).click();
  await expect(page.getByRole("button", { name: `Restore ${made[1].identifier}` })).toHaveCount(0);

  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [{ action: "put", model: "team_triage", fields: { team_id: team.id, enabled: false } }],
  });
});

test("the queue is decided from the keyboard, several at once", async ({ page }) => {
  const { ws, directory } = await workspace(page);
  const team = directory.teams.find((t: { key: string }) => t.key === "DES");
  const tag = unique("Keyed");
  const made = [];
  for (const name of ["one", "two", "three"]) {
    made.push(
      await send(page, "POST", `/workspaces/${ws}/issues`, {
        team_id: team.id,
        title: `${tag} ${name}`,
      }),
    );
  }
  const triage = (enabled: boolean) => ({
    action: "put",
    model: "team_triage",
    fields: { team_id: team.id, enabled },
  });
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [
      triage(true),
      ...made.map((issue) => ({
        action: "put",
        model: "issue_triage",
        fields: { team_id: team.id, issue_id: issue.id },
      })),
    ],
  });

  await page.goto("/demo/team/DES/triage");
  const rows = page.getByRole("listitem", { name: new RegExp(tag) });
  await expect(rows).toHaveCount(3);
  await rows.first().hover();
  await page.keyboard.press("x");
  await page.keyboard.press("Shift+ArrowDown");
  await page.keyboard.press("2");
  const dialog = page.getByRole("dialog", { name: "Decline 2 issues" });
  await dialog.getByRole("button", { name: "Decline" }).click();
  await expect(rows).toHaveCount(1);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await rows.first().hover();
  await page.keyboard.press("h");
  await page.getByRole("menuitem", { name: "1 week" }).click();
  await expect(rows).toHaveCount(0);

  await send(page, "POST", `/workspaces/${ws}/records`, { writes: [triage(false)] });
});
