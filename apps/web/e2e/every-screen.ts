/** Every screen of the app, for the checks that walk through all of them. */
import { expect, type Page } from "@playwright/test";
import { send, unique, workspace } from "./support";

const SETTINGS = [
  "",
  "/agents",
  "/connect",
  "/delete-account",
  "/github",
  "/import",
  "/labels",
  "/members",
  "/notifications",
  "/preferences",
  "/profile",
  "/teams",
  "/teams/ENG",
  "/templates",
  "/tokens",
  "/webhooks",
  "/workspace",
].map((page) => `settings${page}`);

/** The paths under the workspace, one of each kind made where the seeded data has none. */
export async function everyScreen(page: Page): Promise<string[]> {
  const { ws, team, directory } = await workspace(page);
  const me = directory.me.user_id as string;
  const records = async (model: string): Promise<{ id: string; team_id?: string }[]> => {
    const held = await page.request.get(`/api/web/workspaces/${ws}/records/${model}`);
    return (await held.json()).rows;
  };
  const one = async (model: string, fields: Record<string, unknown>) => {
    const found = (await records(model)).find((r) => !r.team_id || r.team_id === team.id);
    if (found) return found.id;
    const made = await send(page, "POST", `/workspaces/${ws}/records`, {
      writes: [{ action: "insert", model, fields }],
    });
    return made.ids[0] as string;
  };
  const today = Math.floor(Date.now() / 86_400_000);
  const project = await one("project", { name: unique("Audited") });
  const cycle = await one("cycle", { team_id: team.id, starts_at: today, ends_at: today + 13 });
  const initiative = await one("initiative", { name: unique("Audited") });
  const document = await one("document", { team_id: team.id, title: unique("Audited") });
  const view = await one("view", {
    name: unique("Audited"),
    owner_id: me,
    shared: false,
    filter: "{}",
  });
  const dashboard = await one("dashboard", {
    name: unique("Audited"),
    creator_id: me,
    tiles: "[]",
  });
  return [
    "my-issues",
    "inbox",
    "agent",
    "drafts",
    "search",
    "members",
    "projects",
    `project/${project}`,
    `project/${project}/overview`,
    "initiatives",
    `initiative/${initiative}`,
    "pulse",
    "documents",
    `document/${document}`,
    "views",
    `view/${view}`,
    "dashboards",
    `dashboard/${dashboard}`,
    "cycles",
    `cycle/${cycle}`,
    "team/ENG",
    "team/ENG/cycles",
    "team/ENG/triage",
    "team/ENG/archive",
    "issue/ENG-1",
    ...SETTINGS,
  ];
}

/** Open `screen` and wait until it shows what it has. */
export async function open(page: Page, screen: string) {
  await page.goto(`/demo/${screen}`);
  await page.waitForLoadState("load");
  await expect(page.locator("main")).not.toBeEmpty();
  await expect(page.getByRole("status", { name: /Loading/ })).toHaveCount(0);
  await page.waitForTimeout(250);
}
