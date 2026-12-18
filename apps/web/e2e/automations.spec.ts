import { expect, type Page } from "@playwright/test";
import { send, signIn, test, workspace } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a rule can be tried with typed values, and nothing is saved", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const stored = () => send(page, "GET", `/workspaces/${ws}/records/team_automation`);
  const before = await stored();

  await page.goto("/demo/settings/automations?team=ENG");
  await section(page, "Issues")
    .getByRole("button", { name: "Try without changing anything" })
    .click();
  await page.getByLabel("Close unchanged issues").selectOption("30");
  await page.getByLabel("Archive closed issues").selectOption("30");
  const asked = page.waitForResponse((r) => r.url().endsWith(`/${team.id}/automation/preview`));
  await page.getByRole("button", { name: "Preview" }).click();
  const answer = await asked;
  expect(answer.request().postDataJSON()).toEqual({
    close_after_days: 30,
    archive_after_days: 30,
  });
  const found = await answer.json();
  await expect(
    page.getByText(new RegExp(`^Would close ${found.close.total} issues?$`)),
  ).toBeVisible();
  await expect(
    page.getByText(new RegExp(`^Would archive ${found.archive.total} issues?$`)),
  ).toBeVisible();
  await expect(page.getByText(/not the notifications or webhooks/)).toBeVisible();
  expect(await stored()).toEqual(before);

  // An answer does not stay beside values it was not asked for.
  await page.getByLabel("Close unchanged issues").selectOption("90");
  await expect(page.getByText(/^Would close/)).toHaveCount(0);
});

const section = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

async function openCycleTry(page: Page) {
  await page.goto("/demo/settings/automations?team=ENG");
  const cycles = section(page, "Cycles");
  await cycles.getByRole("button", { name: "Try without changing anything" }).click();
  return cycles;
}

/** Answers listings of records with these rows, whether asked for alone or with others. */
async function answerListings(page: Page, listings: Record<string, unknown[]>) {
  await page.route(/\/records[/?]/, async (route) => {
    const url = new URL(route.request().url());
    const response = await route.fetch();
    const json = await response.json();
    const of = url.searchParams.get("of")?.split(",");
    const alone = listings[url.pathname.split("/").pop() ?? ""];
    if (!of && alone) json.rows = alone;
    of?.forEach((asked, index) => {
      const rows = listings[asked.split(":")[0] ?? ""];
      if (rows) json.listings[index].rows = rows;
    });
    await route.fulfill({ response, json });
  });
}

const issue = (n: number) => ({
  id: `00000000-0000-7000-8000-00000000000${n}`,
  identifier: `ENG-999${n}`,
  title: "An issue gone quiet",
  state_id: "00000000-0000-7000-8000-000000000000",
});

test("a preview shows it is loading, then announces what it cannot show", async ({ page }) => {
  let release = () => {};
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  await page.route("**/automation/preview", async (route) => {
    await held;
    await route.fulfill({
      json: {
        // Every affected issue hidden, then only some of them.
        close: { total: 3, hidden: 3, examples: [] },
        archive: { total: 23, hidden: 1, examples: [1, 2, 3, 4, 5].map(issue) },
      },
    });
  });
  await page.goto("/demo/settings/automations?team=ENG");
  await section(page, "Issues")
    .getByRole("button", { name: "Try without changing anything" })
    .click();
  // Screen readers only announce what appears inside a region that was already there.
  const announced = page
    .getByRole("region", { name: "Issues", exact: true })
    .locator('[aria-live="polite"]');
  await expect(announced).toHaveCSS("display", "flex");
  await page.getByRole("button", { name: "Preview" }).click();
  const pending = page.getByRole("button", { name: "Loading..." });
  await expect(pending).toHaveAttribute("aria-disabled", "true");
  await expect(pending).toHaveCSS("opacity", "0.4");
  release();

  await expect(announced).toContainText("Would close 3 issues");
  await expect(announced).toContainText("3 of them you cannot see");
  await expect(announced).toContainText("1 of them you cannot see");
  await expect(page.getByRole("list", { name: "Would close 3 issues" })).toHaveCount(0);
  const archived = page.getByRole("list", { name: "Would archive 23 issues" });
  await expect(archived.getByRole("listitem")).toHaveCount(5);
});

test("the cycle rule can be tried with typed values, and nothing is saved", async ({ page }) => {
  const { ws, team } = await workspace(page);
  const stored = async () =>
    Promise.all(
      ["cycle_rule", "cycle"].map((model) =>
        send(page, "GET", `/workspaces/${ws}/records/${model}`),
      ),
    );
  const before = await stored();

  const cycles = await openCycleTry(page);
  await cycles.getByLabel("Cycle length").selectOption("6");
  await cycles.getByLabel("Move unfinished issues", { exact: true }).click();
  const asked = page.waitForResponse((r) => r.url().endsWith(`/${team.id}/cycle-rule/preview`));
  await cycles.getByRole("button", { name: "Preview" }).click();
  const answer = await asked;
  expect(answer.request().postDataJSON()).toMatchObject({
    cadence_weeks: 6,
    auto_start: true,
    rollover: false,
  });
  const found = await answer.json();
  expect(found.mac_will_run).toBe(true);
  const created = found.new_cycles.length;
  await expect(
    cycles.getByText(
      created ? new RegExp(`^Would create ${created} cycles?$`) : /^Nothing would happen today\.$/,
    ),
  ).toBeVisible();
  await expect(cycles.getByText(/Cycle numbers are given/)).toBeVisible();
  expect(await stored()).toEqual(before);

  // An answer does not stay beside values it was not asked for.
  await cycles.getByLabel("Cycle length").selectOption("2");
  await expect(cycles.getByText(/Cycle numbers are given/)).toHaveCount(0);
});

test("a cycle preview lists new cycles and the issues that would move", async ({ page }) => {
  await page.route("**/cycle-rule/preview", (route) =>
    route.fulfill({
      json: {
        mac_will_run: true,
        // 2026-03-02 to 2026-03-15.
        new_cycles: [{ starts_on: 20514, ends_on: 20527 }],
        moves: [
          {
            starts_on: 20514,
            ends_on: 20527,
            total: 8,
            hidden: 1,
            examples: [1, 2, 3, 4, 5].map(issue),
          },
        ],
      },
    }),
  );
  const cycles = await openCycleTry(page);
  await cycles.getByRole("button", { name: "Preview" }).click();
  await expect(cycles.getByRole("list", { name: "Would create 1 cycle" })).toContainText(
    /Mar 2.+Mar 15/,
  );
  const moved = cycles.getByRole("list", { name: /^Would move 8 issues to Mar 2.+Mar 15/ });
  await expect(moved.getByRole("listitem")).toHaveCount(5);
  await expect(cycles.getByText("1 of them you cannot see")).toBeVisible();
});

test("a cycle rule no Mac runs is not reported as having nothing to do", async ({ page }) => {
  await page.route("**/cycle-rule/preview", (route) =>
    route.fulfill({ json: { mac_will_run: false, new_cycles: [], moves: [] } }),
  );
  const cycles = await openCycleTry(page);
  await cycles.getByRole("button", { name: "Preview" }).click();
  await expect(cycles.getByText(/^Nothing will run: no admin/)).toBeVisible();
  await expect(cycles.getByText(/Nothing would happen/)).toHaveCount(0);
});

test("a team that follows its parent's cycles is tried with the parent's rule", async ({
  page,
}) => {
  const { team } = await workspace(page);
  const rows = [{ id: team.id, team_id: team.id, parent_id: team.id, inherits: 8 }];
  await answerListings(page, { team_profile: rows });
  const cycles = await openCycleTry(page);
  await expect(cycles.getByText(/follows its parent’s cycles/)).toBeVisible();
  await expect(cycles.getByLabel("Cycle length")).toHaveCount(0);
});

test("the saved rule is what is tried until something else is picked, on request only", async ({
  page,
}) => {
  const { team } = await workspace(page);
  const saved = { cadence_weeks: 2, auto_start: false, cooldown_days: 3, rollover: true };
  await answerListings(page, { cycle_rule: [{ id: team.id, team_id: team.id, ...saved }] });
  const asked: unknown[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/cycle-rule/preview")) asked.push(r.postDataJSON());
  });
  const cycles = await openCycleTry(page);
  const length = cycles.getByLabel("Cycle length");
  await expect(length).toHaveValue("2");
  await length.selectOption("4");
  await length.selectOption("2");
  await cycles.getByLabel("Move unfinished issues", { exact: true }).click();
  await cycles.getByLabel("Move unfinished issues", { exact: true }).click();
  expect(asked).toEqual([]);

  const answered = page.waitForResponse((r) => r.url().endsWith("/cycle-rule/preview"));
  await cycles.getByRole("button", { name: "Preview" }).click();
  await answered;
  expect(asked).toEqual([saved]);
});

test("a rule never saved is tried from what the page shows", async ({ page }) => {
  await answerListings(page, { cycle_rule: [] });
  const asked: { cadence_weeks: number; rollover: boolean }[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/cycle-rule/preview")) asked.push(r.postDataJSON());
  });
  const cycles = await openCycleTry(page);
  const rollover = cycles.getByRole("switch", { name: "Move unfinished issues", exact: true });
  const run = cycles.getByRole("button", { name: "Preview" });
  await expect(rollover).not.toBeChecked();
  await run.click();
  await expect.poll(() => asked.at(-1)?.rollover).toBe(false);

  // Saving a length for the first time also turns the moves on: the try says so.
  await cycles.getByLabel("Cycle length").selectOption("2");
  await expect(rollover).toBeChecked();
  await run.click();
  await expect.poll(() => asked.at(-1)).toMatchObject({ cadence_weeks: 2, rollover: true });
});

test("someone who is not an admin is not offered the cycle preview", async ({ page }) => {
  await page.route("**/directory", async (route) => {
    const response = await route.fetch();
    const json = await response.json();
    json.me.role = 1;
    await route.fulfill({ response, json });
  });
  await page.goto("/demo/settings/automations?team=ENG");
  const cycles = section(page, "Cycles");
  await expect(cycles.getByLabel("Move unfinished issues", { exact: false })).toBeDisabled();
  await page.waitForLoadState("networkidle");
  await expect(cycles.getByRole("button", { name: "Try without changing anything" })).toHaveCount(
    0,
  );
});

const ADD_STARTED = "When an issue without a cycle is started, then add it to the current one";
const ROLLOVER = "When a cycle ends, then move unfinished issues to the next";

test("every rule has one line with its state, and opening the page writes nothing", async ({
  page,
}) => {
  const written: string[] = [];
  page.on("request", (r) => {
    if (r.url().includes("/api/web/") && r.method() !== "GET") written.push(r.url());
  });
  await page.goto("/demo/settings/automations?team=ENG");
  const overview = section(page, "At a glance");
  for (const rule of [
    "When nobody touches an issue, then close it",
    "When an issue has been closed for a while, then archive it",
    "When cycles run out, then create the next ones",
    ROLLOVER,
    ADD_STARTED,
    "When an issue without a cycle is completed, then add it to the current one",
    "When an issue comes from outside the team, then put it in triage",
  ]) {
    await expect(overview.getByRole("listitem").filter({ hasText: rule })).toHaveCount(1);
  }
  await page.waitForLoadState("networkidle");
  expect(written).toEqual([]);
});

test("a switch of the overview writes the setting shown below", async ({ page }) => {
  await page.goto("/demo/settings/automations?team=ENG");
  const overview = section(page, "At a glance");
  const line = overview.getByRole("listitem").filter({ hasText: ADD_STARTED });
  const above = line.getByRole("switch");
  const below = section(page, "Cycles").getByRole("switch", { name: ADD_STARTED, exact: true });
  const was = await below.isChecked();

  await above.click();
  await expect(below).toBeChecked({ checked: !was });
  await expect(line.getByText(was ? "Off" : "On", { exact: true })).toBeVisible();
  await above.click();
  await expect(below).toBeChecked({ checked: was });
});

test("a rule that was never saved, or that nothing runs, is not shown as on", async ({ page }) => {
  await answerListings(page, { cycle_rule: [] });
  await page.goto("/demo/settings/automations?team=ENG");
  const overview = section(page, "At a glance");
  const line = overview.getByRole("listitem").filter({ hasText: ROLLOVER });
  await expect(line.getByText("Off", { exact: true })).toBeVisible();
  await expect(line.getByRole("switch")).not.toBeChecked();
});

test("a cycle rule with no admin in the team reads as not running", async ({ page }) => {
  const { team } = await workspace(page);
  const rule = { cadence_weeks: 2, auto_start: true, cooldown_days: 0, rollover: true };
  await answerListings(page, {
    cycle_rule: [{ id: team.id, team_id: team.id, ...rule }],
    membership: [],
  });
  await page.goto("/demo/settings/automations?team=ENG");
  const overview = section(page, "At a glance");
  for (const rule of ["When cycles run out", ROLLOVER]) {
    await expect(overview.getByRole("listitem").filter({ hasText: rule })).toContainText(
      "Not running: no admin in the team",
    );
  }
});

/** Holds writes of records back from the server, and keeps what they asked for. */
async function catchWrites(page: Page) {
  const writes: { model: string; fields: Record<string, unknown> }[] = [];
  await page.route(/\/records$/, async (route) => {
    if (route.request().method() !== "POST") return route.fallback();
    writes.push(...route.request().postDataJSON().writes);
    await route.fulfill({ json: { ids: [] } });
  });
  return writes;
}

const TRIAGE = "When an issue comes from outside the team, then put it in triage";
const ADD_COMPLETED = "When an issue without a cycle is completed, then add it to the current one";

test("a switch of the overview changes only what it names", async ({ page }) => {
  const { team } = await workspace(page);
  const own = { id: team.id, team_id: team.id };
  const rule = { cadence_weeks: 3, auto_start: true, cooldown_days: 4, rollover: false };
  await answerListings(page, {
    team_automation: [{ ...own, close_after_days: 0, archive_after_days: 30 }],
    cycle_rule: [{ ...own, ...rule }],
    cycle_auto_add: [{ ...own, started: true, completed: false }],
    team_triage: [{ ...own, enabled: false, require_priority: true }],
  });
  const writes = await catchWrites(page);
  await page.goto("/demo/settings/automations?team=ENG");
  const line = (name: string) =>
    section(page, "At a glance").getByRole("listitem").filter({ hasText: name });

  await expect(line("close it").getByText("Off", { exact: true })).toBeVisible();
  await expect(line("archive it")).toContainText("After 30 days");
  await expect(line("archive it").getByText("On", { exact: true })).toBeVisible();
  for (const name of [ROLLOVER, ADD_COMPLETED, TRIAGE]) {
    await line(name).getByRole("switch").click();
  }
  await expect
    .poll(() => writes.map(({ model, fields }) => ({ model, fields })))
    .toEqual([
      { model: "cycle_rule", fields: { team_id: team.id, ...rule, rollover: true } },
      { model: "cycle_auto_add", fields: { team_id: team.id, started: true, completed: true } },
      { model: "team_triage", fields: { team_id: team.id, enabled: true, require_priority: true } },
    ]);
});

test("cycles run only on the Mac of an admin who is in the team", async ({ page }) => {
  const { team } = await workspace(page);
  const rule = { cadence_weeks: 2, auto_start: true, cooldown_days: 0, rollover: true };
  const admin = { id: team.id, user_id: team.id, team_id: null, role: 2 };
  const memberships = [admin];
  await answerListings(page, {
    cycle_rule: [{ id: team.id, team_id: team.id, ...rule }],
    membership: memberships,
  });
  const cycles = section(page, "At a glance")
    .getByRole("listitem")
    .filter({ hasText: "When cycles run out" });
  await page.goto("/demo/settings/automations?team=ENG");
  await expect(cycles).toContainText("Not running: no admin in the team");

  memberships.push({ ...admin, team_id: team.id, role: 0 } as never);
  await page.reload();
  await expect(cycles).toContainText("On, on an admin’s Mac");
});

test("a parent's rule that cannot be read is not shown as off", async ({ page }) => {
  const { team } = await workspace(page);
  const parent = "00000000-0000-7000-8000-000000000001";
  await answerListings(page, {
    team_profile: [{ id: team.id, team_id: team.id, parent_id: parent, inherits: 8 }],
    cycle_rule: [],
  });
  await page.goto("/demo/settings/automations?team=ENG");
  const line = section(page, "At a glance").getByRole("listitem").filter({ hasText: ROLLOVER });
  await expect(line).toContainText("Follows the parent team");
  await expect(line.getByRole("switch")).toHaveCount(0);
  // Nor is there a switch below for a value the parent overrides.
  const cycles = section(page, "Cycles");
  await expect(cycles.getByText("Follows the parent team")).toBeVisible();
  await expect(cycles.getByRole("switch", { name: ROLLOVER, exact: true })).toHaveCount(0);
});

test("a rule never saved reads the same above and below", async ({ page }) => {
  await answerListings(page, { cycle_rule: [] });
  await page.goto("/demo/settings/automations?team=ENG");
  const below = section(page, "Cycles").getByRole("switch", {
    name: ROLLOVER,
    exact: true,
  });
  await expect(below).toBeEnabled();
  await expect(below).not.toBeChecked();
});

test("someone who is not an admin gets no switch above", async ({ page }) => {
  await page.route("**/directory", async (route) => {
    const response = await route.fetch();
    const json = await response.json();
    json.me.role = 1;
    await route.fulfill({ response, json });
  });
  await page.goto("/demo/settings/automations?team=ENG");
  const overview = section(page, "At a glance");
  await expect(overview.getByRole("listitem").filter({ hasText: ROLLOVER })).toBeVisible();
  await expect(overview.getByRole("switch")).toHaveCount(0);
  await expect(overview.getByText("move the linked issue")).toHaveCount(0);
});

const CONNECTION = { id: "c", account: "acme", created_at: 0, health: "healthy" };

/** Answers the code connections and webhooks, and keeps what is changed. */
async function answerCode(
  page: Page,
  given: { teamId: string; merge: boolean; github?: boolean; gitlab?: boolean; revoked?: boolean },
) {
  const state = { id: given.teamId, name: "Engineering", key: "ENG", states: [] };
  const on_merge = given.merge ? given.teamId : null;
  const teams = [{ ...state, enabled: true, on_start: null, on_review: null, on_merge }];
  const connection = {
    ...CONNECTION,
    revoked: given.revoked ?? false,
    synced_at: null,
    next_sync_at: null,
    changed_at: null,
    problem: null,
    repositories: [],
  };
  const app = { configured: true, background: true, delayed_since: null };
  const found = (has?: boolean) =>
    has ? { ...app, connections: [connection], teams } : { ...app, connections: [], teams: [] };
  const connector = (id: string, has?: boolean) => ({
    connector: {
      id,
      name: id,
      summary: "",
      sign_in: "",
      abilities: [],
      events: [],
      resources: null,
      settings: [],
      link_hosts: [],
      page: null,
      webhook_path: null,
    },
    configured: true,
    connections: has ? 1 : 0,
    revoked: has && given.revoked ? 1 : 0,
  });
  const sent: unknown[] = [];
  await page.route(
    /\/core\/workspaces\/[^/]+\/(github|webhooks|connectors|integrations)/,
    (route) => {
      const request = route.request();
      if (request.method() === "PUT") {
        sent.push(request.postDataJSON());
        return route.fulfill({ status: 204 });
      }
      const path = new URL(request.url()).pathname;
      if (path.endsWith("/integrations/github")) {
        return route.fulfill({ json: found(given.github) });
      }
      if (path.endsWith("/integrations/gitlab")) {
        const extra = { choices: [], resources: [], labels: {} };
        const { connector: description } = connector("gitlab", given.gitlab);
        return route.fulfill({
          json: { ...found(given.gitlab), ...extra, connector: description },
        });
      }
      if (path.endsWith("/connectors")) {
        const connectors = [connector("github", given.github), connector("gitlab", given.gitlab)];
        return route.fulfill({ json: { background: true, connectors } });
      }
      if (path.endsWith("/webhooks")) {
        const hook = { events: ["issue"], enabled: true, waiting: 0, failed: 0, latest: null };
        return route.fulfill({
          json: {
            configured: true,
            webhooks: [
              { ...hook, id: "a", url: "https://one.example/in", creator_is_admin: true },
              { ...hook, id: "b", url: "https://two.example/in", creator_is_admin: false },
            ],
          },
        });
      }
      const hooked = { configured: true, connected: false, local_only: false, webhook_url: null };
      return route.fulfill({ json: { ...hooked, teams: [] } });
    },
  );
  return sent;
}

const glance = (page: Page, text: string) =>
  section(page, "At a glance").getByRole("listitem").filter({ hasText: text });

test("Git rules and webhooks say whether they run, and their switch turns them off", async ({
  page,
}) => {
  const { team } = await workspace(page);
  const sent = await answerCode(page, { teamId: team.id, merge: true, gitlab: true });
  await page.goto("/demo/settings/automations?team=ENG");
  const git = glance(page, "move the linked issue");
  await expect(git.getByText("On", { exact: true })).toBeVisible();
  await expect(glance(page, "one.example").getByText("On", { exact: true })).toBeVisible();
  await expect(glance(page, "two.example")).toContainText("Not running: paused");
  await git.getByRole("switch").click();
  await glance(page, "one.example").getByRole("switch").click();
  await expect.poll(() => sent).toEqual([{ enabled: false }, { enabled: false }]);
});

test("a Git rule behind a revoked connection is not shown as on", async ({ page }) => {
  const { team } = await workspace(page);
  await answerCode(page, { teamId: team.id, merge: true, github: true, revoked: true });
  await page.goto("/demo/settings/automations?team=ENG");
  await expect(glance(page, "move the linked issue")).toContainText(
    "Not running: nothing connected",
  );
});

test("a Git rule that moves nothing reads as off", async ({ page }) => {
  const { team } = await workspace(page);
  await answerCode(page, { teamId: team.id, merge: false, github: true });
  await page.goto("/demo/settings/automations?team=ENG");
  await expect(
    glance(page, "move the linked issue").getByText("Off", { exact: true }),
  ).toBeVisible();
});
