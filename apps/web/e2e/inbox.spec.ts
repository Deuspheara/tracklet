import { expect } from "@playwright/test";
import { OWNER, send, signIn, test, unique, workspace } from "./support";

/** Someone else of the seeded workspace. */
const COLLEAGUE = "grace2@demo.test";

const span = (text: string, style: object = {}) => ({ text, ...style });
const line = (kind: string, spans: object[] = [], indent = 0) => ({ kind, spans, indent });

test("an assignment arrives in the inbox, with the issue's text as it was written", async ({
  browser,
  page,
}) => {
  const other = await browser.newContext();
  const colleague = await other.newPage();
  await signIn(colleague, COLLEAGUE);
  await signIn(page, OWNER);
  await page.goto("/demo/inbox");
  const { ws, directory, team } = await workspace(colleague);
  const owner = directory.users.find((u: { email: string }) => u.email === OWNER);

  const title = unique("Every kind of block");
  const made = await send(colleague, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title,
    priority: 2,
    description: [
      line("heading2", [span("Plan")]),
      line("paragraph", [
        span("Ask "),
        span(`@${owner.name}`, { mention: `u:${owner.id}` }),
        span(" to try "),
        span("bold", { bold: true }),
        span(" and "),
        span("code()", { code: true }),
        span("."),
      ]),
      line("bullet", [span("first")]),
      line("bullet", [span("nested")], 1),
      line("todo", [span("open")]),
      line("done", [span("finished")]),
      line("quote", [span("as someone said")]),
      line("code", [span("let answer = 42;")]),
      line("table", [span("Name\tState")]),
      line("table", [span("sync\tready")]),
      line("toggle", [span("More")]),
      line("detail", [span("inside the section")]),
    ],
  });
  await send(colleague, "POST", `/workspaces/${ws}/issues/${made.id}/comments`, {
    lines: [line("paragraph", [span("I can reproduce this on the latest build.")])],
  });
  await send(colleague, "PATCH", `/workspaces/${ws}/issues/${made.id}`, { assignee_id: owner.id });
  await other.close();

  // It appears without reloading, and is counted beside the inbox.
  const inbox = page
    .getByRole("navigation", { name: "Main" })
    .getByRole("link", { name: /^Inbox/ });
  const counted = async () => {
    const held = await page.request.get(`/api/web/workspaces/${ws}/inbox`);
    return `Inbox${(await held.json()).unread || ""}`;
  };
  const row = page.getByRole("button", { name: new RegExp(title) }).first();
  await expect(row).toBeVisible();
  await expect(row.getByRole("img", { name: "Unread" })).toBeVisible();
  await expect(inbox).toHaveText(await counted());
  await row.click();
  await expect(row.getByRole("img", { name: "Unread" })).toHaveCount(0);
  await expect(inbox).toHaveText(await counted());
  const description = page.getByRole("textbox", { name: "Description" });
  await expect(description.getByRole("heading", { name: "Plan" })).toBeVisible();
  await expect(description.getByRole("cell", { name: "ready" })).toBeVisible();
  await expect(page.getByText("I can reproduce this on the latest build.")).toBeVisible();
  await page.screenshot({ path: "screens/inbox-open-dark.png" });
  await page.goto(`/demo/issue/${made.identifier}`);
  await expect(description).toBeVisible();
  await page.screenshot({ path: "screens/issue-rich-dark.png" });
  await page.evaluate(() => localStorage.setItem("tracklet.theme", "light"));
  await page.reload();
  await expect(description).toBeVisible();
  await page.screenshot({ path: "screens/issue-rich-light.png" });
});
