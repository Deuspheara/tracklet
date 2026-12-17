import { expect, type Page } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

/** What a test added, taken away again: the other files share the database. */
const added: { model: string; id: string }[] = [];

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test.afterEach(async ({ page }) => {
  if (!added.length) return;
  const { ws } = await workspace(page);
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: added.splice(0).map((made) => ({ action: "delete", ...made })),
  });
});

async function add(page: Page, model: string, fields: Record<string, unknown>) {
  const { ws } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [{ action: "insert", model, fields }],
  });
  const id = made.ids[0] as string;
  added.push({ model, id });
  return id;
}

test("a mid-width list squeezes no pill to a dot", async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 700 });
  await page.goto("/demo/team/ENG");
  const rows = page.locator("[data-issue-row]");
  await rows.first().waitFor();
  const squeezed = await rows.evaluateAll((all) =>
    all.flatMap((row) => {
      const pills = row.querySelector('a[href*="/issue/"] + div') as HTMLElement;
      const bottom = pills.getBoundingClientRect().bottom;
      return [...pills.querySelectorAll("span")]
        .filter((text) => {
          const box = text.getBoundingClientRect();
          const cut = text.scrollWidth > text.clientWidth + 1;
          return !text.children.length && cut && box.width < 40 && box.top < bottom - 1;
        })
        .map((text) => text.textContent);
    }),
  );
  expect(squeezed).toEqual([]);
});

test("the cycle headers stay readable on a phone", async ({ page }) => {
  const { team } = await workspace(page);
  // Far enough ahead to overlap no other cycle, and upcoming: the header has the most to hold.
  const start = Math.floor(Date.now() / 86_400_000) + 400;
  const name = unique("Planned");
  const id = await add(page, "cycle", {
    name,
    team_id: team.id,
    starts_at: start,
    ends_at: start + 13,
  });
  await page.setViewportSize({ width: 390, height: 780 });
  for (const [path, title] of [
    ["team/ENG/cycles", "Cycles"],
    [`cycle/${id}`, name],
  ] as const) {
    await page.goto(`/demo/${path}`);
    const header = page.locator("header").first();
    await expect(header.getByText(title).first()).toBeVisible();
    const cut = await header.evaluate((el) =>
      [...el.querySelectorAll<HTMLElement>("h1, h1 *, nav a, nav span")]
        .filter((e) => e.clientWidth > 1 && e.scrollWidth > e.clientWidth + 1)
        .map((e) => e.textContent),
    );
    expect(cut, path).toEqual([]);
  }
});

test("inviting someone who is a member says so and sends nothing", async ({ page }) => {
  let sent = 0;
  page.on("request", (r) => {
    if (r.method() === "POST" && r.url().endsWith("/invitations")) sent++;
  });
  await page.goto("/demo/settings/members");
  await page.getByRole("button", { name: "Invite", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Email").fill("ADA0@demo.test");
  await dialog.getByRole("button", { name: "Send invitation" }).click();
  await expect(dialog.getByRole("alert")).toContainText("already a member");
  expect(sent).toBe(0);
});

test("a very long link ends in an ellipsis in its card", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Long link"),
  });
  const path = `/workspaces/${ws}/issues/${made.id ?? made.issue.id}`;
  const issue = await (await page.request.get(`/api/web${path}`)).json();
  const url = `https://example.com/${"a".repeat(250)}`;
  await send(page, "PUT", `${path}/description`, {
    base_version: issue.description.version,
    lines: [{ kind: "paragraph", spans: [{ text: url, link: url }] }],
  });
  await page.goto(`/demo/issue/${issue.identifier ?? issue.issue.identifier}`);
  const card = page.locator(".rich-text p.link-card");
  await expect(card).toBeVisible();
  // A flex box draws no ellipsis for the text inside it.
  await expect(card).toHaveCSS("display", "block");
  await expect(card).toHaveCSS("text-overflow", "ellipsis");
});

test("a label name already used is refused, new or renamed", async ({ page }) => {
  const name = unique("Twice");
  const other = unique("Other");
  await add(page, "label", { name, color: "#888888" });
  await add(page, "label", { name: other, color: "#888888" });
  await page.goto("/demo/settings/labels");
  await page.getByRole("textbox", { name: "Name of the new label" }).fill(name.toUpperCase());
  await expect(page.getByRole("alert")).toContainText("already exists");
  await expect(page.getByRole("button", { name: "Add label" })).toBeDisabled();
  await page.getByRole("textbox", { name: "Name of the new label" }).fill("");
  const field = page.getByRole("textbox", { name: new RegExp(other) });
  await field.fill(name);
  await field.press("Enter");
  await expect(page.getByText(`A label named “${name}” already exists.`)).toBeVisible();
});
