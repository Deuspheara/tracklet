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

test("Git rules and webhooks say whether they run, and their switch turns them off", async ({
  page,
}) => {
  const { team } = await workspace(page);
  const rule = { id: team.id, name: "Engineering", key: "ENG", states: [] };
  const moves = { enabled: true, on_start: null, on_review: null, on_merge: team.id };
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
        const app = { configured: true, background: true, delayed_since: null };
        return route.fulfill({ json: { ...app, connections: [], teams: [{ ...rule, ...moves }] } });
      }
      if (path.endsWith("/connectors")) {
        return route.fulfill({ json: { background: true, connectors: [] } });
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
  await page.goto("/demo/settings/automations?team=ENG");
  const line = (text: string) =>
    section(page, "At a glance").getByRole("listitem").filter({ hasText: text });
  await expect(line("move the linked issue")).toContainText("Not running: nothing connected");
  await expect(line("one.example").getByText("On", { exact: true })).toBeVisible();
  await expect(line("two.example")).toContainText("Not running: paused");
  await line("move the linked issue").getByRole("switch").click();
  await line("one.example").getByRole("switch").click();
  await expect.poll(() => sent).toEqual([{ enabled: false }, { enabled: false }]);
});
