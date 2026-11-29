import { expect } from "@playwright/test";
import { send, signIn, test, unique, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("search finds issues and projects and remembers; Space peeks; ? lists the keys", async ({
  page,
}) => {
  const { ws, team } = await workspace(page);
  const tag = unique("Needle");
  await send(page, "POST", `/workspaces/${ws}/issues`, {
    team_id: team.id,
    title: tag,
    priority: 1,
    description: [{ kind: "paragraph", spans: [{ text: "Found in the haystack" }] }],
  });
  await page.goto("/demo/inbox");
  await page.getByRole("navigation", { name: "Main" }).waitFor();
  await page.keyboard.press("/");
  const search = page.getByRole("searchbox", { name: "Search" });
  await search.fill(tag);
  await expect(page.getByRole("region", { name: "Issues" })).toContainText(tag);
  await search.fill("Atlas");
  await expect(page.getByRole("region", { name: "Projects" })).toContainText("Project Atlas");
  await search.press("Enter");
  await search.fill("");
  await expect(page.getByRole("region", { name: "Recent searches" })).toContainText("Atlas");

  const words = encodeURIComponent(
    JSON.stringify({ clauses: [{ f: "title", o: "is", v: [{ t: tag }] }] }),
  );
  await page.goto(`/demo/team/ENG?filter=${words}`);
  await expect(page.getByRole("link", { name: tag })).toBeVisible();
  await page.keyboard.press("j");
  await page.keyboard.press("Space");
  const peek = page.getByRole("complementary", { name: "Peek" });
  await expect(peek).toContainText("Found in the haystack");
  await page.screenshot({ path: "screens/peek-dark.png" });
  await page.keyboard.press("Escape");
  await expect(peek).toHaveCount(0);

  await page.keyboard.press("?");
  await expect(page.getByRole("dialog", { name: "Keyboard shortcuts" })).toContainText("Peek");
});

test("the keys go places, open lists and step through a list", async ({ page }) => {
  await page.goto("/demo/team/ENG");
  await page.getByRole("button", { name: /^In Progress \d+/ }).waitFor();
  const press = async (...keys: string[]) => {
    for (const key of keys) await page.keyboard.press(key);
  };
  await press("f");
  await expect(page.getByPlaceholder("Filter...")).toBeVisible();
  await press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await press("v");
  await expect(page.getByRole("combobox", { name: "Grouping", exact: true })).toBeVisible();
  await press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await press("Shift+V");
  await expect(page).toHaveURL(/board/);
  await press("Shift+V");
  await expect(page.getByRole("button", { name: /^In Progress \d+/ })).toBeVisible();

  // Open the first issue, then step to the next.
  await press("j", "Enter");
  await expect(page).toHaveURL(/\/issue\/ENG-\d+/);
  const first = page.url();
  await expect(page.getByText(/^1 \/ \d+$/)).toBeVisible();
  await press("Alt+ArrowDown");
  await expect(page.getByText(/^2 \/ \d+$/)).toBeVisible();
  await press("Alt+ArrowUp");
  await expect(page).toHaveURL(first);

  await page.getByRole("button", { name: "Back" }).focus();
  await press("o", "p");
  await expect(page.getByPlaceholder("Open project...")).toBeVisible();
  await press("Enter");
  await expect(page).toHaveURL(/\/project\/[^/]+\/overview/);
  await press("g", "w");
  await expect(page).toHaveURL(/\/views$/);
  await press("g", "v");
  await expect(page).toHaveURL(/\/team\/[A-Z0-9]+$/);

  await press("ControlOrMeta+k");
  await page.getByRole("combobox").fill("new initiative");
  await page.getByRole("option", { name: "New initiative…" }).click();
  await expect(page.getByRole("dialog").getByText("New initiative")).toBeVisible();
});
