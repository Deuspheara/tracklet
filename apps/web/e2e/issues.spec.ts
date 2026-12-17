import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a team list groups, loads more as it scrolls and filters", async ({ page }) => {
  await page.goto("/demo/team/ENG");
  await expect(page).toHaveTitle("Engineering Issues · Tracklet");
  await expect(page.getByRole("button", { name: /^In Progress \d+/ })).toBeVisible();
  const second = page.waitForResponse((r) => r.url().includes("cursor="));
  const list = page.locator("main .overflow-y-auto").last();
  await expect
    .poll(async () => {
      await list.evaluate((el) => el.scrollBy(0, 4000));
      return list.evaluate((el) => el.scrollTop);
    })
    .toBeGreaterThan(4000);
  await second;

  await page.getByRole("button", { name: "Filter", exact: true }).click();
  await page.getByRole("option", { name: "Priority" }).click();
  await page.getByRole("option", { name: "Urgent" }).click();
  await page.keyboard.press("Escape");
  await expect(page).toHaveURL(/filter=/);
  await expect(page.getByRole("img", { name: "Urgent" }).first()).toBeVisible();
  await expect(page.getByRole("img", { name: "Low", exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "Remove the priority filter" }).click();
  await expect(page).not.toHaveURL(/filter=/);
});

test("create an issue, change it, write in it and comment", async ({ page }) => {
  const title = unique("Browser made");
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  await page.keyboard.press("c");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: "Create issue" }).click();
  await expect(dialog.getByRole("alert")).toHaveText("An issue needs a title");
  await dialog.getByLabel("Issue title").fill(title);
  await dialog.getByLabel("Description").click();
  await page.keyboard.type("Written before it existed");
  await page.keyboard.press("ControlOrMeta+Enter");
  await page.getByRole("button", { name: "View issue" }).click();
  // The dialog may still be fading out, with its own "Description" box: only the issue's is meant.
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue(title);
  await expect(page).toHaveTitle(new RegExp(`^ENG-\\d+ ${title} · Tracklet$`));
  await expect(page.getByRole("textbox", { name: "Description" })).toHaveText(
    "Written before it existed",
  );

  const rail = page.getByRole("complementary", { name: "Properties" });
  await rail.getByRole("button", { name: /^Status:/ }).click();
  await page.getByRole("option", { name: "In Progress" }).click();
  await expect(rail.getByRole("button", { name: "Status: In Progress" })).toBeVisible();
  await expect(page.getByText("moved from Todo to In Progress")).toBeVisible();
  await rail.getByRole("button", { name: /^Priority:/ }).click();
  // The digit keys choose, as on the desktop.
  await page.keyboard.press("2");
  await expect(rail.getByRole("button", { name: "Priority: Urgent" })).toBeVisible();

  // Written at once, while the last menu may still be fading: the cursor stays in the text.
  await page.getByRole("textbox", { name: "Description" }).click();
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.press("Backspace");
  await page.keyboard.type("# Steps");
  await page.keyboard.press("Enter");
  await page.keyboard.type("[ ] open the app");
  await expect
    .poll(async () => {
      const { ws } = await workspace(page);
      const identifier = new URL(page.url()).pathname.split("/").at(-1);
      const now = await (
        await page.request.get(`/api/web/workspaces/${ws}/issues/${identifier}`)
      ).json();
      return now.description.lines.at(-1)?.spans[0]?.text;
    })
    .toBe("open the app");

  await page.getByRole("textbox", { name: /Leave a comment/ }).click();
  await page.keyboard.type("Seen **today**");
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(page.locator("article article strong")).toHaveText("today");

  await page.reload();
  await expect(page.getByRole("heading", { name: "Steps" })).toBeVisible();
  await expect(page.getByRole("checkbox").first()).not.toBeChecked();
  await expect(page.locator("article article strong")).toHaveText("today");
  await expect(rail.getByRole("button", { name: "Status: In Progress" })).toBeVisible();
});

test("changes made elsewhere arrive, and a description is never overwritten", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Shared"),
  });
  const path = `/workspaces/${ws}/issues/${made.id}`;
  await page.goto(`/demo/issue/${made.identifier}`);
  await expect(page.getByRole("status").filter({ hasText: "Online" })).toBeVisible();
  const title = page.getByRole("textbox", { name: "Title" });
  await expect(title).toHaveValue(made.title);

  await send(page, "PATCH", path, { title: "Renamed elsewhere" });
  await expect(title).toHaveValue("Renamed elsewhere");

  const line = (text: string) => [{ kind: "paragraph", spans: [{ text }] }];
  const description = page.getByRole("textbox", { name: "Description" });
  // Hold our own save back until someone else's has landed.
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/description", async (route) => {
    await held;
    await route.continue();
  });
  const sent = page.waitForRequest("**/description");
  await description.click();
  await page.keyboard.type("my words");
  await sent;
  const current = await (await page.request.get(`/api/web${path}`)).json();
  await send(page, "PUT", `${path}/description`, {
    lines: line("their words"),
    base_version: current.description.version,
  });
  release();

  await expect(page.getByRole("alert")).toContainText("Someone else changed this description");
  await expect(description).toHaveText("my words");
  await page.getByRole("button", { name: "Keep mine" }).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
  await expect
    .poll(async () => {
      const now = await (await page.request.get(`/api/web${path}`)).json();
      return now.description.lines[0]?.spans[0]?.text;
    })
    .toBe("my words");
});

test("the keyboard moves through a list and the command menu finds issues", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const title = unique("Findable needle");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title,
  });
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  await page.keyboard.press("j");
  await page.keyboard.press("s");
  await expect(page.getByRole("dialog").getByPlaceholder("Change status...")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/demo\/issue\/ENG-\d+/);

  await page.keyboard.press("ControlOrMeta+k");
  await page.getByPlaceholder("Type a command or search...").fill(title);
  await page.getByRole("option", { name: new RegExp(title) }).click();
  await expect(page).toHaveURL(new RegExp(`/demo/issue/${made.identifier}$`));
});

test("delete an issue and take it back", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Short lived"),
  });
  await page.goto(`/demo/issue/${made.identifier}`);
  await page.getByRole("button", { name: "Issue actions" }).click();
  await page.getByRole("menuitem", { name: "Delete…" }).click();
  await expect(page).toHaveURL(/my-issues/);
  // Leaving by the address bar would cut off a request still on its way.
  const restored = page.waitForResponse((r) => r.url().endsWith("/restore"));
  await page.getByRole("button", { name: "Undo" }).click();
  await restored;
  await page.goto(`/demo/issue/${made.identifier}`);
  await expect(page.getByRole("textbox", { name: "Title" })).toBeVisible();
  await expect(page.getByText("This issue is deleted.")).toHaveCount(0);
});

test("an issue is worked on from the keyboard, the command menu and the right button", async ({
  page,
}) => {
  const { ws, team, directory } = await workspace(page);
  const title = unique("Commanded");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title,
  });
  const now = async () =>
    (await (await page.request.get(`/api/web/workspaces/${ws}/issues/${made.identifier}`)).json())
      .issue;
  await page.goto(`/demo/issue/${made.identifier}`);
  await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue(title);

  // I: mine.
  await page.keyboard.press("i");
  await expect.poll(async () => (await now()).assignee_id).toBe(directory.me.user_id);
  // D: a typed date.
  await page.keyboard.press("d");
  await page.getByPlaceholder(/^Type a date/).fill("2027-03-05");
  await page.keyboard.press("Enter");
  await expect.poll(async () => (await now()).due_on).toBe(20_882);
  // E: the estimate, on an issue's page.
  await page.keyboard.press("e");
  await page.getByRole("option", { name: /^3 points/ }).click();
  await expect.poll(async () => (await now()).estimate).toBe(3);
  // G then P goes to the projects and opens no priority menu on the way.
  await page.keyboard.press("g");
  await page.keyboard.press("p");
  await expect(page).toHaveURL(/\/projects$/);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await page.goto(`/demo/issue/${made.identifier}`);
  await page.getByRole("textbox", { name: "Title" }).waitFor();
  await page.keyboard.press("ControlOrMeta+Period");
  await page.getByRole("combobox").fill("make recurring");
  await page.getByRole("option", { name: "Make recurring…" }).click();
  await page.getByRole("option", { name: "Every week" }).click();
  await expect(page.getByText(/^Repeats after /)).toBeVisible();

  // The right button, on a row of a list found by its words.
  const words = encodeURIComponent(
    JSON.stringify({
      clauses: [{ f: "title", o: "is", v: [{ t: title }] }],
      any: false,
      groups: [],
    }),
  );
  await page.goto(`/demo/team/ENG?filter=${words}`);
  const row = page.getByRole("link", { name: title });
  await row.click({ button: "right" });
  await page.getByRole("menuitem", { name: "Change" }).hover();
  await page.getByRole("menuitem", { name: "Priority", exact: true }).hover();
  await page.getByRole("menuitem", { name: "High" }).click();
  await expect.poll(async () => (await now()).priority).toBe(2);
  // Keys and the pointer are the menu's until it has closed, which a slow machine takes a
  // moment to do.
  await expect(page.getByRole("menu")).toHaveCount(0);
  // The cursor is on that row: Shift+E estimates it and E archives it.
  await row.hover();
  await page.keyboard.press("Shift+E");
  await page.getByRole("option", { name: /^8 points/ }).click();
  await expect.poll(async () => (await now()).estimate).toBe(8);
  await row.hover();
  await page.keyboard.press("e");
  await expect(page.getByText(`${made.identifier} archived`)).toBeVisible();
  // The notice covers the list: it has to be opaque.
  await expect(page.locator("[data-sonner-toast]")).not.toHaveCSS(
    "background-color",
    "rgba(0, 0, 0, 0)",
  );
  await expect(row).toHaveCount(0);
});

test("changes to issues are undone and redone", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("Regretted"),
  });
  const priority = async () =>
    (await (await page.request.get(`/api/web/workspaces/${ws}/issues/${made.identifier}`)).json())
      .issue.priority;
  await page.goto(`/demo/issue/${made.identifier}`);
  await page.getByRole("textbox", { name: "Title" }).waitFor();
  await page.keyboard.press("p");
  await page.getByRole("option", { name: /^High/ }).click();
  await expect.poll(priority).toBe(2);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.getByText(`Undone: ${made.identifier}`)).toBeVisible();
  await expect.poll(priority).toBe(0);
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await expect.poll(priority).toBe(2);

  // Deleting leaves the page; ⌘Z brings the issue back.
  await page.keyboard.press("ControlOrMeta+Backspace");
  await expect(page).toHaveURL(/my-issues/);
  const restored = page.waitForResponse((r) => r.url().endsWith("/restore"));
  await page.keyboard.press("ControlOrMeta+z");
  await restored;
  await page.goto(`/demo/issue/${made.identifier}`);
  await expect(page.getByText("This issue is deleted.")).toHaveCount(0);
});

test("the tab is named after the page", async ({ page }) => {
  await page.goto("/demo/inbox");
  await expect(page).toHaveTitle("Inbox · Tracklet");
  await page.getByRole("link", { name: "My issues" }).first().click();
  await expect(page).toHaveTitle("My issues · Tracklet");
  await page.goto("/demo/settings/labels");
  await expect(page).toHaveTitle("Labels · Tracklet");
});

test("a row does not cut a title while there is empty room beside it", async ({ page }) => {
  const { ws, team, directory } = await workspace(page);
  const started = team.states.find((state: { name: string }) => state.name === "In Progress");
  const made = await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: unique("A title long enough to be cut on a narrow window but not on every one"),
    priority: 1,
    state_id: started?.id,
    project_id: directory.projects[0].id,
    label_ids: directory.labels.slice(0, 2).map((label: { id: string }) => label.id),
    due_on: 20_900,
  });
  const newest = encodeURIComponent(JSON.stringify({ ordering: "Created" }));
  await page.goto(`/demo/team/ENG?display=${newest}`);
  const row = page.locator("[data-issue-row]").filter({ hasText: made.title });
  await expect(row).toBeVisible();

  let cut = 0;
  let counted = 0;
  for (let width = 1440; width >= 800; width -= 40) {
    await page.setViewportSize({ width, height: 900 });
    // Every label is either drawn or named by the "+N" chip.
    const names = directory.labels.slice(0, 2).map((label: { name: string }) => label.name);
    await expect
      .poll(
        () =>
          row.evaluate((el, wanted) => {
            const more = el.querySelector("[data-row-more] [role=img]");
            const said = more?.getAttribute("aria-label") ?? "";
            const drawn = [...el.querySelectorAll("[data-row-extras] button > span")].filter(
              (pill) => {
                const box = pill.getBoundingClientRect();
                const frame = (
                  pill.closest("[data-row-extras]") as Element
                ).getBoundingClientRect();
                return box.top < frame.bottom - 1 && box.left >= frame.left - 1;
              },
            );
            return wanted.filter(
              (name: string) =>
                !said.includes(name) && !drawn.some((pill) => pill.textContent === name),
            );
          }, names),
        { message: `labels hidden without a word at ${width}px` },
      )
      .toEqual([]);
    if (await row.locator("[data-row-more]").count()) counted += 1;
    // From the end of the title to the first thing drawn after it.
    const seen = await row.evaluate((el) => {
      const title = el.querySelector(":scope > a") as HTMLElement;
      const end = title.getBoundingClientRect().right;
      const drawn = [
        ...el.querySelectorAll("[data-row-extras] > *, :scope > time, :scope > button"),
      ].map((item) => {
        const box = item.getBoundingClientRect();
        const frame = (item.parentElement as Element).getBoundingClientRect();
        const inside = box.top < frame.bottom - 1 && box.right > frame.left + 1;
        return inside && box.width > 0 && box.left >= end - 1 ? box.left - end : Infinity;
      });
      // Pills on the visible line that stick out of their box, so are drawn in part.
      const sliced = [...el.querySelectorAll("[data-row-extras] > *")].filter((item) => {
        const box = item.getBoundingClientRect();
        const frame = (item.parentElement as Element).getBoundingClientRect();
        return box.top < frame.bottom - 1 && box.width > 0 && box.left < frame.left - 1;
      }).length;
      return { cut: title.scrollWidth > title.clientWidth, gap: Math.min(...drawn), sliced };
    });
    expect(seen.sliced, `a pill drawn in part at ${width}px`).toBe(0);
    if (!seen.cut) continue;
    cut += 1;
    expect(seen.gap, `empty room beside a cut title at ${width}px`).toBeLessThanOrEqual(20);
  }
  expect(cut, "the title was never cut: the check saw nothing").toBeGreaterThan(0);
  expect(counted, "the chip never showed: the check saw nothing").toBeGreaterThan(0);
});
