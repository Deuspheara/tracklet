import { expect, type Page } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

async function twoIssues(page: Page) {
  const { ws, team } = await workspace(page);
  const tag = unique("Linked");
  const make = (n: number) =>
    send(page, "POST", `/workspaces/${ws}/issues`, { team_id: team.id, title: `${tag} ${n}` });
  return { ws, tag, one: await make(1), two: await make(2) };
}

const menu = async (page: Page, item: string, then?: string) => {
  await page.getByRole("button", { name: "Issue actions" }).click();
  await page.getByRole("menuitem", { name: item }).click();
  if (then) await page.getByRole("menuitem", { name: then }).click();
};

async function pick(page: Page, dialog: string, words: string) {
  const search = page.getByRole("dialog", { name: dialog });
  await search.getByRole("combobox").fill(words);
  await search.getByRole("option", { name: new RegExp(words) }).click();
}

test("an issue is related to another, given a parent and copied", async ({ page }) => {
  const { tag, one, two } = await twoIssues(page);
  await page.goto(`/demo/issue/${one.identifier}`);

  await menu(page, "Add relation…");
  await page.getByRole("option", { name: "Mark as blocked by…" }).click();
  await pick(page, "Mark as blocked by", `${tag} 2`);
  const relations = page.getByRole("region", { name: "Relations" });
  await expect(relations).toContainText(two.identifier);
  await page.screenshot({ path: "screens/issue-links-dark.png" });
  await relations.getByRole("link", { name: new RegExp(two.identifier) }).hover();
  await page.getByRole("button", { name: `Remove the relation with ${two.identifier}` }).click();
  await expect(relations).toHaveCount(0);

  await menu(page, "Set parent…");
  await pick(page, "Parent issue", `${tag} 2`);
  await expect(page.getByText("Sub-issue of")).toBeVisible();
  await page.getByRole("button", { name: "Remove the parent" }).click();
  await expect(page.getByText("Sub-issue of")).toHaveCount(0);

  await menu(page, "Remind me");
  await page.getByRole("option", { name: "Tomorrow" }).click();
  await expect(page.getByText("Reminder set: tomorrow")).toBeVisible();
  await menu(page, "Remind me");
  await page.getByRole("option", { name: /^Remove reminder/ }).click();

  await menu(page, "Duplicate");
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue(`Copy of ${tag} 1`);
});

test("a comment is rewritten, and an estimate and a milestone are set", async ({ page }) => {
  const { ws, one } = await twoIssues(page);
  const projects = await (await page.request.get(`/api/web/workspaces/${ws}/projects`)).json();
  const project = projects[0];
  const milestone = unique("Beta");
  await send(page, "POST", `/workspaces/${ws}/records`, {
    writes: [
      { action: "insert", model: "milestone", fields: { project_id: project.id, name: milestone } },
    ],
  });
  await send(page, "PATCH", `/workspaces/${ws}/issues/${one.id}`, { project_id: project.id });
  await send(page, "POST", `/workspaces/${ws}/issues/${one.id}/comments`, {
    lines: [{ kind: "paragraph", spans: [{ text: "First thought" }] }],
  });
  await page.goto(`/demo/issue/${one.identifier}`);

  await page.getByText("First thought").hover();
  await page.getByRole("button", { name: "Comment actions" }).click();
  await page.getByRole("menuitem", { name: "Edit comment" }).click();
  const box = page.getByRole("textbox", { name: "Edit comment" });
  await box.press("End");
  await box.pressSequentially(", and a second");
  await page.getByRole("button", { name: "Save comment" }).click();
  await expect(box).toHaveCount(0);
  await expect(page.getByText("First thought, and a second")).toBeVisible();

  await page.getByRole("button", { name: "Milestone: none" }).click();
  await page.getByRole("option", { name: milestone }).click();
  await expect(page.getByRole("button", { name: `Milestone: ${milestone}` })).toBeVisible();
  await page.getByRole("button", { name: "Estimate" }).click();
  await page.getByRole("button", { name: "5", exact: true }).click();
  await expect(page.getByRole("button", { name: "Estimate" })).toContainText("5 points");

  await page.reload();
  await expect(page.getByRole("button", { name: `Milestone: ${milestone}` })).toBeVisible();
  await expect(page.getByText("First thought, and a second")).toBeVisible();
});

// A 1×1 red pixel.
const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGP4z8DwHwAFAAH/iZk9HQAAAABJRU5ErkJggg==",
  "base64",
);

test("a file is attached, shown in the text, and taken away", async ({ page }) => {
  const { one } = await twoIssues(page);
  await page.goto(`/demo/issue/${one.identifier}`);

  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Attach files" }).click();
  await (await chooser).setFiles({ name: "notes.md", mimeType: "", buffer: Buffer.from("# Hi") });
  const files = page.getByRole("region", { name: "Attachments" });
  await expect(files.getByRole("link", { name: /notes\.md/ })).toBeVisible();

  const description = page.getByRole("textbox", { name: "Description" });
  await description.click();
  const picked = page.waitForEvent("filechooser");
  await page.keyboard.type("/image");
  await page.getByRole("option", { name: "Image or file" }).click();
  await (await picked).setFiles({ name: "dot.png", mimeType: "image/png", buffer: PIXEL });
  const image = description.getByRole("img", { name: "dot.png" });
  await expect(image).toBeVisible();
  // It was fetched, not only named.
  await expect.poll(() => image.evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(1);
  await image.hover();
  // The width is saved a moment later; leaving by a reload before that would cut it off.
  const saved = page.waitForResponse(
    (r) => r.url().endsWith("/description") && !!r.request().postData()?.includes("#50"),
  );
  await description.getByRole("button", { name: "50%" }).click();
  await saved;
  await page.screenshot({ path: "screens/issue-files-dark.png" });
  await page.getByRole("textbox", { name: "Title" }).click();
  await page.reload();
  await expect(description.getByRole("img", { name: "dot.png" })).toHaveAttribute("style", /50%/);

  await files.getByRole("link", { name: /notes\.md/ }).hover();
  await files.getByRole("button", { name: "Remove notes.md" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
  await expect(files.getByRole("link", { name: /notes\.md/ })).toHaveCount(0);
});

test("a new issue takes files, and a file in its text is a chip with its size", async ({
  page,
}) => {
  await page.keyboard.press("c");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Issue title").fill("Filed with a file");
  const chooser = page.waitForEvent("filechooser");
  await dialog.getByRole("button", { name: "Attach files" }).click();
  const file = { name: "quote.pdf", mimeType: "application/pdf", buffer: Buffer.from("%PDF") };
  await (await chooser).setFiles(file);
  await dialog.getByRole("button", { name: /^Create/ }).click();
  await page.getByRole("button", { name: "View" }).click();
  const files = page.getByRole("region", { name: "Attachments" });
  await expect(files.getByRole("link", { name: /quote\.pdf/ })).toBeVisible();

  const description = page.getByRole("textbox", { name: "Description" });
  await description.click();
  const picked = page.waitForEvent("filechooser");
  await page.keyboard.type("/image");
  await page.getByRole("option", { name: "Image or file" }).click();
  await (await picked).setFiles(file);
  const chip = description.getByRole("link", { name: /quote\.pdf/ });
  await expect(chip.locator("svg[data-kind=pdf]")).toBeVisible();
  await expect(chip).toContainText("KB");
  // The caret at the end of the line goes after the size, not between the name and it.
  await page.keyboard.press("End");
  const size = await chip.locator(".file-size").boundingBox();
  const caret = await page.evaluate(() => {
    const at = getSelection()?.getRangeAt(0).getClientRects()[0];
    return at ? { x: at.x, y: at.y } : null;
  });
  if (caret && size && caret.y < size.y + size.height) {
    expect(caret.x).toBeGreaterThanOrEqual(size.x + size.width - 1);
  }
});

test("people and blocks are typed with @ and /", async ({ page }) => {
  const { one } = await twoIssues(page);
  await page.goto(`/demo/issue/${one.identifier}`);
  const description = page.getByRole("textbox", { name: "Description" });
  await description.click();
  await page.keyboard.type("/head");
  await page.getByRole("option", { name: "Heading 2" }).click();
  await page.keyboard.type("Asked");
  await page.keyboard.press("Enter");
  await page.keyboard.type("@Ada");
  await expect(page.getByRole("option", { name: /Ada Moreau/ })).toBeVisible();
  await page.keyboard.press("Enter");
  await page.keyboard.type("to look");
  await expect(description.locator(".mention")).toHaveText("@Ada Moreau");
  await page.getByRole("textbox", { name: "Title" }).click();
  await expect(page.getByText("Saving...")).toHaveCount(0);
  await page.reload();
  await expect(description.getByRole("heading", { name: "Asked" })).toBeVisible();
  await expect(description.locator(".mention")).toHaveText("@Ada Moreau");

  // In a dialog, choosing from the menu keeps the dialog.
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  await page.keyboard.press("c");
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Description").click();
  await page.keyboard.type("@Ada");
  await page.getByRole("option", { name: /Ada Moreau/ }).click();
  await expect(dialog.locator(".mention")).toHaveText("@Ada Moreau");
  await page.keyboard.type("/");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("listbox", { name: "Suggestions" })).toHaveCount(0);
  await expect(dialog).toBeVisible();
});

test("tables grow, diagrams are drawn, sections fold and links are cards", async ({ page }) => {
  const { ws, one } = await twoIssues(page);
  await send(page, "PUT", `/workspaces/${ws}/issues/${one.id}/description`, {
    base_version: (
      await (await page.request.get(`/api/web/workspaces/${ws}/issues/${one.id}`)).json()
    ).description.version,
    lines: [
      { kind: "table", spans: [{ text: "Name\tState" }] },
      { kind: "table", spans: [{ text: "sync\tready" }] },
      { kind: "diagram", spans: [{ text: "graph LR" }] },
      { kind: "diagram", spans: [{ text: "A[Draft] --> B[Done]" }] },
      { kind: "toggle", spans: [{ text: "More" }] },
      { kind: "detail", spans: [{ text: "hidden away" }] },
      { kind: "paragraph", spans: [{ text: "https://github.com/acme/app" }] },
    ],
  });
  await page.goto(`/demo/issue/${one.identifier}`);
  const description = page.getByRole("textbox", { name: "Description" });
  await expect(description.getByRole("img", { name: "Diagram: Draft, Done" })).toBeVisible();
  await expect(description.locator(".link-card")).toHaveAttribute("data-site", "GitHub");

  await description.getByRole("cell", { name: "ready" }).click();
  const tools = page.getByRole("toolbar", { name: "Table" });
  await tools.getByRole("button", { name: "Add row" }).click();
  await expect(description.getByRole("row")).toHaveCount(3);

  const more = description.getByText("More");
  await more.click({ position: { x: 4, y: 8 } });
  await expect(description.getByText("hidden away")).toBeHidden();
  await more.click({ position: { x: 4, y: 8 } });
  await expect(description.getByText("hidden away")).toBeVisible();
  await page.screenshot({ path: "screens/editor-blocks-dark.png" });
});

test("an issue is handed to an agent", async ({ page }) => {
  const { ws, team, directory } = await workspace(page);
  const known = directory.users.find((u: { is_agent: boolean }) => u.is_agent);
  const name = known?.name ?? "Scout";
  if (!known) await send(page, "POST", `/core/workspaces/${ws}/agents`, { name });
  const one = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("For an agent"),
  });
  await page.goto(`/demo/issue/${one.identifier}`);
  const rail = page.getByRole("complementary", { name: "Properties" });
  // People are assigned; agents are delegated to.
  await rail.getByRole("button", { name: /^Assignee:/ }).click();
  await expect(page.getByRole("option", { name: "No assignee" })).toBeVisible();
  // An option is named by the avatar and the name; several agents may share one.
  const agent = page.getByRole("option", { name: new RegExp(name) });
  await expect(agent).toHaveCount(0);
  await page.keyboard.press("Escape");
  await rail.getByRole("button", { name: "Delegate: none" }).click();
  await agent.first().click();
  await expect(rail.getByRole("button", { name: `Delegate: ${name}` })).toBeVisible();
  await expect(page.getByText(`set delegate to ${name}`)).toBeVisible();
  await page.reload();
  await expect(rail.getByRole("button", { name: `Delegate: ${name}` })).toBeVisible();
});

test("an issue's branch name and ID are copied", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  const { ws, team } = await workspace(page);
  const one = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: "Fix: the login -- bug!",
  });
  await page.goto(`/demo/issue/${one.identifier}`);
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText());
  await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Shift+Period");
  await expect
    .poll(clipboard)
    .toMatch(new RegExp(`^[a-z0-9-]+/${one.identifier.toLowerCase()}-fix-the-login-bug$`));
  await page.getByRole("button", { name: "Issue actions" }).click();
  await page.getByRole("menuitem", { name: "Copy", exact: true }).click();
  await page.getByRole("menuitem", { name: "Copy ID" }).click();
  await expect.poll(clipboard).toBe(one.identifier);
});

test("a thread's replies fold away", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const one = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Talked about"),
  });
  const line = (text: string) => [{ kind: "paragraph", spans: [{ text }] }];
  const comments = `/workspaces/${ws}/issues/${one.id}/comments`;
  const asked = await send(page, "POST", comments, { lines: line("A question") });
  await send(page, "POST", comments, {
    lines: line("An answer"),
    parent_id: asked.comments[0].id,
  });
  await page.goto(`/demo/issue/${one.identifier}`);
  await expect(page.getByText("An answer")).toBeVisible();
  await page.getByRole("button", { name: "Hide 1 reply" }).click();
  await expect(page.getByText("An answer")).toHaveCount(0);
  await page.getByRole("button", { name: "Show 1 reply" }).click();
  await expect(page.getByText("An answer")).toBeVisible();
});

test("sub-issues are put in order", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Steps");
  const parent = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
    sub_issues: [`${tag} one`, `${tag} two`, `${tag} three`],
  });
  await page.goto(`/demo/issue/${parent.identifier}`);
  const parts = page.getByRole("link", { name: new RegExp(`${tag} (one|two|three)`) });
  const order = () =>
    parts.allTextContents().then((all) => all.map((text) => text.split(" ").at(-1)));
  await expect.poll(order).toEqual(["one", "two", "three"]);
  await parts.nth(2).hover();
  await page
    .getByRole("button", { name: /^Move ENG-\d+ up$/ })
    .nth(2)
    .click();
  await expect.poll(order).toEqual(["one", "three", "two"]);
  // Dropped on the upper half of the first.
  await parts.nth(2).dragTo(parts.nth(0), { targetPosition: { x: 40, y: 4 } });
  await expect.poll(order).toEqual(["two", "one", "three"]);
  await page.reload();
  await expect.poll(order).toEqual(["two", "one", "three"]);
});

test("an issue moves to another team and keeps its comments", async ({ page }) => {
  const { ws, directory, team } = await workspace(page);
  type Team = { id: string; key: string; name: string };
  const other: Team =
    directory.teams.find((t: Team) => t.key !== "ENG") ??
    (await send(page, "POST", `/workspaces/${ws}/teams`, { name: "Moves", key: "MOV" }));
  const tag = unique("Moving");
  const issue = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
  });
  await send(page, "POST", `/workspaces/${ws}/issues/${issue.id}/comments`, {
    lines: [{ kind: "paragraph", spans: [{ text: `${tag} said` }] }],
  });
  await page.goto(`/demo/issue/${issue.identifier}`);
  await expect(page.getByText(`${tag} said`)).toBeVisible();

  await menu(page, "Move to team…");
  await expect(page.getByRole("combobox", { name: "Move to team" })).toBeFocused();
  await page.getByRole("option", { name: new RegExp(`^${other.key}\\s`) }).click();
  await expect(page).toHaveURL(new RegExp(`/demo/issue/${other.key}-\\d+$`));
  await expect(page.getByText(`${tag} said`)).toBeVisible();
  await expect(page.getByText(tag, { exact: true }).first()).toBeVisible();
});

test("the branch an agent works on shows on the issue, with its chip, as it changes", async ({
  page,
}) => {
  const { ws, one } = await twoIssues(page);
  // An agent's key, made as a person makes one for their tool.
  await page.goto("/demo/settings/connect");
  await page.getByRole("button", { name: "Create key" }).click();
  await expect(page.getByText("Key created")).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "Copy setup" }).click();
  const setup = await page.evaluate(() => navigator.clipboard.readText());
  const key = /Bearer (agt_[A-Za-z0-9_-]+)/.exec(setup)?.[1] ?? "";
  expect(key).not.toBe("");
  const agent = (method: "PUT" | "DELETE", data?: object) =>
    page.request.fetch(`http://127.0.0.1:8097/api/v1/issues/${one.id}/branch?workspace=${ws}`, {
      method,
      data: data && { workspace: ws, ...data },
      headers: { authorization: `Bearer ${key}` },
    });

  await page.goto(`/demo/issue/${one.identifier}`);
  const code = page.getByRole("region", { name: "Code" });
  await expect(code).toHaveCount(0);
  expect((await agent("PUT", { branch: "web-trk-208", status: "uncommitted" })).status()).toBe(200);
  // Heard live: no reload.
  const row = code.getByLabel(/works on web-trk-208/);
  await expect(row).toContainText("Uncommitted");
  await expect(row).toContainText("web-trk-208");
  expect((await agent("PUT", { branch: "web-trk-208", status: "pushed" })).status()).toBe(200);
  await expect(row).toContainText("Pushed");
  await page.screenshot({ path: "screens/issue-branch-dark.png" });
  expect((await agent("DELETE")).status()).toBe(200);
  await expect(code).toHaveCount(0);
});

test("where an agent stands shows on the issue, with its proof, as it changes", async ({
  page,
}) => {
  const { ws, one } = await twoIssues(page);
  await page.goto("/demo/settings/connect");
  await page.getByRole("button", { name: "Create key" }).click();
  await expect(page.getByText("Key created")).toBeVisible();
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.getByRole("button", { name: "Copy setup" }).click();
  const setup = await page.evaluate(() => navigator.clipboard.readText());
  const key = /Bearer (agt_[A-Za-z0-9_-]+)/.exec(setup)?.[1] ?? "";
  const agent = (method: "PUT" | "DELETE", data?: object) =>
    page.request.fetch(`http://127.0.0.1:8097/api/v1/issues/${one.id}/checkpoint?workspace=${ws}`, {
      method,
      data: data && { workspace: ws, ...data },
      headers: { authorization: `Bearer ${key}` },
    });

  await page.goto(`/demo/issue/${one.identifier}`);
  const resume = page.getByRole("region", { name: "Where it stands" });
  await expect(resume).toHaveCount(0);
  const written = await agent("PUT", {
    step: "Server done, web left to do",
    next: "Draw the section",
    tests: "cargo test: 134 passed",
    not_verified: "The phones",
    pr_url: "https://example.com/pull/1",
    capture_url: "https://example.com/capture.png",
  });
  expect(written.status()).toBe(200);
  // Heard live: no reload.
  await expect(resume).toContainText("Server done, web left to do");
  await expect(resume).toContainText("The phones");
  await expect(resume.getByRole("link", { name: "https://example.com/pull/1" })).toBeVisible();
  await resume.scrollIntoViewIfNeeded();
  await page.screenshot({ path: "screens/issue-checkpoint-dark.png" });
  await page.evaluate(() => localStorage.setItem("tracklet.theme", "light"));
  await page.reload();
  await resume.scrollIntoViewIfNeeded();
  await expect(resume).toContainText("The phones");
  await page.screenshot({ path: "screens/issue-checkpoint-light.png" });
  expect((await agent("DELETE")).ok()).toBe(true);
  await expect(resume).toHaveCount(0);
});

test("each edit of the description is in the feed, with its changes; an admin may delete one", async ({
  page,
  browser,
}) => {
  const { ws, team, directory } = await workspace(page);
  const para = (text: string) => ({ kind: "paragraph", spans: [{ text }] });
  const issue = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("History"),
    description: [para("one"), para("two")],
  });
  const detail = await send(page, "GET", `/workspaces/${ws}/issues/${issue.id}`);
  await send(page, "PUT", `/workspaces/${ws}/issues/${issue.id}/description`, {
    base_version: detail.description.version,
    lines: [para("one"), para("three"), para("four")],
  });

  await page.goto(`/demo/issue/${issue.identifier}`);
  const activity = page.getByRole("region", { name: "Activity" });
  await expect(activity.getByRole("button", { name: /^wrote the description/ })).toBeVisible();
  const edit = activity.getByRole("button", {
    name: /^edited the description, 2 added and 1 removed/,
  });
  await edit.click();
  const dialog = page.getByRole("dialog");
  const changes = dialog.getByRole("region", { name: "Changes" });
  await expect(changes).toContainText("three");
  await expect(changes.getByRole("row").filter({ hasText: "two" })).toContainText("−");
  await page.screenshot({ path: "screens/description-history-dark.png" });

  // A member sees the changes, and no way to delete them.
  const member = directory.users.find((u: { email: string }) => u.email === "grace2@demo.test");
  expect(member.role).toBeLessThan(2);
  const other = await browser.newPage();
  await signIn(other, "grace2@demo.test");
  await other.goto(`/demo/issue/${issue.identifier}`);
  await other.getByRole("button", { name: /^edited the description/ }).click();
  await expect(other.getByRole("region", { name: "Changes" })).toContainText("three");
  await expect(other.getByRole("button", { name: /Delete this version/ })).toHaveCount(0);
  await other.close();

  // The owner is an admin.
  await dialog.getByRole("button", { name: "Delete this version…" }).click();
  await dialog.getByRole("button", { name: "Delete version" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(edit).toHaveCount(0);
});

test("an issue is followed or muted from its page, and what one hears follows (TRK-194)", async ({
  page,
  browser,
}) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Followed");
  const issue = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
  });
  const grace = await browser.newPage();
  await signIn(grace, "grace2@demo.test");
  const say = (text: string) =>
    send(grace, "POST", `/workspaces/${ws}/issues/${issue.id}/comments`, {
      lines: [{ kind: "paragraph", spans: [{ text }] }],
    });
  const heard = async () => {
    const inbox = await send(page, "GET", `/workspaces/${ws}/inbox`);
    return inbox.items.filter((i: { title?: string }) => i.title === tag).length;
  };
  // Filtered to this issue: earlier tests fill the list, which draws only the rows in view.
  const onlyThis = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  const subscribedList = async () => {
    await page.goto(`/demo/my-issues?tab=subscribed&filter=${onlyThis}`);
    await expect(page.getByRole("heading", { name: "My issues" })).toBeVisible();
    await expect(page.getByRole("status", { name: /Loading/ })).toHaveCount(0);
    // The row's link: the filter bar also shows the title.
    return page.getByRole("main").getByRole("link", { name: tag });
  };

  // Made by the owner, so followed already: the bell says so.
  await page.goto(`/demo/issue/${issue.identifier}`);
  const bell = page.getByRole("button", { name: /^(Subscribe|Unsubscribe)$/ });
  await expect(bell).toHaveAccessibleName("Unsubscribe");
  await expect(bell).toHaveAttribute("aria-pressed", "true");

  // Muted: no comment reaches the owner, and the issue leaves Subscribed.
  await bell.click();
  await expect(page.getByText(`Unsubscribed from ${issue.identifier}`)).toBeVisible();
  await expect(bell).toHaveAccessibleName("Subscribe");
  await say("Muted, so unheard");
  expect(await heard()).toBe(0);
  await expect(await subscribedList()).toHaveCount(0);

  // Followed again through the command menu: the next comment arrives.
  await page.goto(`/demo/issue/${issue.identifier}`);
  await page.getByRole("button", { name: "Issue actions" }).click();
  await page.getByRole("menuitem", { name: "Subscribe" }).click();
  await expect(bell).toHaveAccessibleName("Unsubscribe");
  await page.screenshot({ path: "screens/issue-subscribed-dark.png" });
  await say("Heard again");
  await expect.poll(heard).toBe(1);
  await expect(await subscribedList()).toBeVisible();
  await grace.close();
});
