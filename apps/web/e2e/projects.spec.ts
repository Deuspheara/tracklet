import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a project is started, described, planned and reported on", async ({ page }) => {
  const name = unique("Launch");
  await page.goto("/demo/projects");
  await page.getByRole("button", { name: "New project" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Name").fill(name);
  await dialog.getByLabel("Team").selectOption({ label: "Engineering" });
  await dialog.getByRole("button", { name: "Create project" }).click();
  await expect(page).toHaveURL(/\/overview$/);
  await expect(page.getByRole("textbox", { name: "Project name" })).toHaveValue(name);

  const rail = page.getByRole("complementary", { name: "Properties" });
  await expect(rail.getByRole("button", { name: "Teams: Engineering" })).toBeVisible();
  await rail.getByRole("button", { name: /^Status:/ }).click();
  await page.getByRole("option", { name: "In progress" }).click();
  await expect(rail.getByRole("button", { name: "Status: In progress" })).toBeVisible();
  await rail.getByRole("button", { name: /^Priority:/ }).click();
  await page.getByRole("option", { name: "High" }).click();
  await rail.getByRole("button", { name: /^Lead:/ }).click();
  await page.getByRole("option", { name: /Ada Moreau/ }).click();
  await expect(rail.getByRole("button", { name: "Lead: Ada Moreau" })).toBeVisible();
  await expect(page.locator("[cmdk-item]")).toHaveCount(0);
  await rail.getByRole("button", { name: /^Members:/ }).click();
  await page.getByRole("option", { name: /Ada Moreau/ }).click();
  await page.keyboard.press("Escape");
  await expect(rail.getByRole("button", { name: "Members: Ada Moreau" })).toBeVisible();
  await rail.getByLabel("Target date").fill("2027-03-01");
  await page.getByRole("textbox", { name: "Summary" }).fill("Ship it");
  await page.getByRole("textbox", { name: "Summary" }).press("Enter");

  const milestones = page.getByRole("region", { name: "Milestones" });
  await milestones.getByRole("textbox", { name: "New milestone" }).fill("Private beta");
  await milestones.getByRole("textbox", { name: "New milestone" }).press("Enter");
  const beta = milestones.getByRole("listitem", { name: "Private beta" });
  await beta.getByRole("button", { name: "Private beta is completed" }).click();
  await expect(
    beta.getByRole("button", { name: "Private beta is completed", pressed: true }),
  ).toBeVisible();

  const updates = page.getByRole("region", { name: "Updates" });
  await updates.getByRole("textbox", { name: "New update" }).fill("Slipping a week");
  await updates.getByLabel("Health").selectOption("at_risk");
  await updates.getByRole("button", { name: "Post update" }).click();
  await expect(updates.getByRole("listitem")).toContainText("At risk");
  await page.screenshot({ path: "screens/project-dark.png" });

  await page.reload();
  await expect(page.getByRole("textbox", { name: "Summary" })).toHaveValue("Ship it");
  await expect(rail.getByRole("button", { name: "Priority: High" })).toBeVisible();
  await expect(rail.getByRole("button", { name: "Lead: Ada Moreau" })).toBeVisible();
  await expect(rail.getByLabel("Target date")).toHaveValue("2027-03-01");
  await expect(updates.getByRole("listitem")).toContainText("Slipping a week");

  // Typed key by key, a date passes through empty and half-written values on its way.
  const start = rail.getByLabel("Start date");
  await start.click({ position: { x: 12, y: 10 } });
  await page.keyboard.type("03152027", { delay: 100 });
  await start.blur();
  await expect(start).toHaveValue("2027-03-15");
  await page.reload();
  await expect(start).toHaveValue("2027-03-15");

  await page.goto("/demo/projects");
  const row = page.getByRole("row", { name: new RegExp(name) });
  await expect(row).toContainText("At risk");
  await expect(row).toContainText("In progress");

  await row.getByRole("link", { name }).click();
  await rail.getByRole("button", { name: "Archive project" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Archive" }).click();
  await expect(page).toHaveURL(/\/projects$/);
  await expect(page.getByRole("link", { name })).toHaveCount(0);
});

test("projects are laid along time, dragged, and told when a dependency is broken", async ({
  page,
}) => {
  const { ws, team } = await workspace(page);
  const [first, second] = [unique("Foundation"), unique("House")];
  const day = (offset: number) => Math.floor(Date.now() / 86_400_000) + offset;
  const make = async (name: string, start: number, target: number) => {
    const made = await send(page, "POST", `/workspaces/${ws}/records`, {
      writes: [
        {
          action: "insert",
          model: "project",
          fields: {
            name,
            summary: "",
            state: 1,
            color: "#5f64d5",
            start_date: day(start),
            target_date: day(target),
          },
        },
      ],
    });
    await send(page, "POST", `/workspaces/${ws}/records`, {
      writes: [
        {
          action: "insert",
          model: "project_team",
          fields: { project_id: made.ids[0], team_id: team.id },
        },
      ],
    });
    return made.ids[0] as string;
  };
  const a = await make(first, 0, 20);
  const b = await make(second, 10, 40);

  await page.goto(`/demo/project/${b}/overview`);
  const rail = page.getByRole("complementary", { name: "Properties" });
  await rail.getByRole("button", { name: /^Blocked by:/ }).click();
  await page.getByRole("option", { name: first }).click();
  await page.keyboard.press("Escape");
  await expect(rail.getByRole("button", { name: `Blocked by: ${first}` })).toBeVisible();
  await page.goto(`/demo/project/${a}/overview`);
  await expect(rail.getByRole("list", { name: "Blocks" })).toContainText(second);

  await page.goto("/demo/projects?view=timeline&team=ENG");
  const broken = `${first} blocks ${second}, and the dates break it`;
  const dependencies = page.getByRole("list", { name: "Dependencies" });
  await expect(dependencies).toContainText(broken);
  const bar = page.getByRole("img", { name: new RegExp(`^${second}:`) });
  await bar.scrollIntoViewIfNeeded();
  const before = await bar.getAttribute("aria-label");
  const box = await bar.boundingBox();
  if (!box) throw new Error("the bar is not drawn");
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  // Months: five pixels a day, so thirty days later.
  await page.mouse.move(box.x + box.width / 2 + 150, box.y + box.height / 2, { steps: 5 });
  await page.screenshot({ path: "screens/timeline-dark.png" });
  const saved = page.waitForResponse((r) => r.request().method() === "POST");
  await page.mouse.up();
  await saved;
  await expect(dependencies).not.toContainText(broken);
  await page.reload();
  await expect(bar).not.toHaveAttribute("aria-label", before ?? "");
});

test("projects are labelled, grouped and filtered", async ({ page }) => {
  const { ws } = await workspace(page);
  const name = unique("Labelled");
  const tag = unique("Area");
  const write = (model: string, fields: object) =>
    send(page, "POST", `/workspaces/${ws}/records`, {
      writes: [{ action: "insert", model, fields }],
    });
  await write("label", { name: tag, color: "#4cb782" });
  const made = await write("project", {
    name,
    summary: "",
    state: 0,
    color: "#5f64d5",
  });
  await page.goto(`/demo/project/${made.ids[0]}/overview`);
  await page.getByRole("button", { name: "Add labels" }).click();
  await page.getByRole("option", { name: tag }).click();
  await page.keyboard.press("Escape");
  const rail = page.locator("main");
  await expect(rail.getByText(tag, { exact: true })).toBeVisible();

  await page.goto("/demo/projects");
  // By status at first, as on the desktop.
  await expect(page.getByRole("rowheader", { name: /^Planned \d+$/ })).toBeVisible();
  await page.getByRole("button", { name: "Display" }).click();
  await page.getByRole("combobox", { name: "Group by" }).selectOption("label");
  await page.keyboard.press("Escape");
  await expect(page.getByRole("rowheader", { name: new RegExp(`^${tag} 1$`) })).toBeVisible();
  await expect(page.getByRole("rowheader", { name: /^No label \d+$/ })).toBeVisible();
  await page.getByRole("button", { name: "Label", exact: true }).click();
  await page.getByRole("option", { name: tag }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("link", { name })).toBeVisible();
  await expect(page.getByRole("table", { name: "Projects" }).getByRole("link")).toHaveCount(1);
  await page.reload();
  await expect(page.getByRole("table", { name: "Projects" }).getByRole("link")).toHaveCount(1);
  await page.getByRole("button", { name: "Clear" }).click();
  await expect(page).not.toHaveURL(/label=/);
});
