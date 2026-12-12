/**
 * Films the home page's feature videos from the real app: starts its own server on made-up data,
 * clicks through the browser app while recording it, then edits the recording (camera, pointer,
 * titles) into `website/static/film/`. See website/README.md.
 *
 *     node scripts/site-film.ts
 *
 * Needs what the e2e tests need (Postgres and storage from docker compose), Docker for its own
 * Temporal and NATS, ffmpeg and cwebp. The agent's model is a stand-in: nothing is paid for.
 */
import { type ChildProcess, spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium, type Locator, type Page } from "@playwright/test";
import { cut, type Edit, type Take } from "./site-film-cut.ts";
import { standInModel } from "./site-film-model.ts";

// Ports and a database of its own: seeding erases what is there, and tests may be running.
const NAME = "tracklet_site";
const DATABASE_URL = `postgres://tracklet:tracklet@localhost:5432/${NAME}`;
const API = "http://127.0.0.1:8197";
const WEB = "http://127.0.0.1:4273";
const MODEL_PORT = 8198;
// The agent's runs are background work: a Temporal of the script's own, gone when it ends.
const TEMPORAL = "tracklet-site-film-temporal";
const TEMPORAL_PORT = 7299;
// Its own bus too: every seeded database has the same workspace id.
const NATS = "tracklet-site-film-nats";
const NATS_PORT = 7298;
const WIDE = { width: 1280, height: 800 };
// The part of the window a phone gets, a square: this wide at least, and at most.

const app = fileURLToPath(new URL("..", import.meta.url));
const root = join(app, "../..");
const site = join(root, "website");
const out = join(site, "static/film");
const work = mkdtempSync(join(tmpdir(), "site-film-"));
const started: ChildProcess[] = [];

function run(
  command: string,
  args: string[],
  cwd = root,
  env: Record<string, string> = {},
): string {
  const done = spawnSync(command, args, {
    cwd,
    env: { ...process.env, ...env },
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (done.status !== 0) throw new Error(`${command} ${args.join(" ")} failed`);
  return done.stdout;
}

async function start(
  command: string,
  args: string[],
  ready: string | null,
  cwd: string,
  env: Record<string, string>,
) {
  if (ready && (await fetch(ready).catch(() => null)))
    throw new Error(`something already answers ${ready}`);
  const child = spawn(command, args, {
    cwd,
    env: { ...process.env, ...env },
    stdio: "ignore",
    detached: true,
  });
  started.push(child);
  if (!ready) return;
  for (let waited = 0; waited < 1200; waited += 1) {
    if ((await fetch(ready).catch(() => null))?.ok) return;
    await new Promise((done) => setTimeout(done, 500));
  }
  throw new Error(`${command} never answered ${ready}`);
}

async function services() {
  const psql = ["compose", "exec", "-T", "postgres", "psql", "-U", "tracklet", "-d", "postgres"];
  // A new database every time: nothing of the last run shows in the pictures.
  run("docker", [...psql, "-qc", `DROP DATABASE IF EXISTS ${NAME} WITH (FORCE)`]);
  run("docker", [...psql, "-qc", `CREATE DATABASE ${NAME}`]);
  spawnSync("docker", ["rm", "-f", TEMPORAL]);
  run("docker", [
    ...["run", "-d", "--rm", "--name", TEMPORAL, "-p", `127.0.0.1:${TEMPORAL_PORT}:7233`],
    ...["--entrypoint", "temporal", "temporalio/admin-tools:1.32.2"],
    ...["server", "start-dev", "--ip", "0.0.0.0", "--namespace", "tracklet", "--log-level", "warn"],
  ]);
  const describe = ["operator", "namespace", "describe", "-n", "tracklet"];
  for (let waited = 0; ; waited += 1) {
    const up = spawnSync("docker", [
      ...["exec", TEMPORAL, "temporal", ...describe, "--address", "127.0.0.1:7233"],
    ]);
    if (up.status === 0) break;
    if (waited > 60) throw new Error("Temporal did not start");
    await new Promise((done) => setTimeout(done, 1000));
  }
  spawnSync("docker", ["rm", "-f", NATS]);
  run("docker", [
    ...["run", "-d", "--rm", "--name", NATS, "-p", `127.0.0.1:${NATS_PORT}:4222`],
    ...["nats:2.11-alpine", "-js"],
  ]);
  // TRACKLET_E2E_SERVER, TRACKLET_E2E_WORKER and TRACKLET_E2E_SEED name binaries already built, as for the e2e tests.
  const cargo = (binary: string | undefined, name: string, args: string[]) =>
    binary ? [binary, args] : ["cargo", ["run", "-q", "-p", name, "--", ...args]];
  const [seed, seedArgs] = cargo(process.env.TRACKLET_E2E_SEED, "seed", [
    ...["--reset", "--issues", "0", "--comments", "0", "--out", join(work, "seed.json")],
  ]) as [string, string[]];
  run(seed, seedArgs, root, { DATABASE_URL });
  const [server, serverArgs] = cargo(process.env.TRACKLET_E2E_SERVER, "server", []) as [
    string,
    string[],
  ];
  const env = {
    DATABASE_URL,
    DEV_AUTH: "1",
    BIND_ADDR: "127.0.0.1:8197",
    PUBLIC_URL: API,
    NATS_URL: `nats://127.0.0.1:${NATS_PORT}`,
    TEMPORAL_ADDRESS: `127.0.0.1:${TEMPORAL_PORT}`,
    TEMPORAL_TASK_QUEUE: "site-film",
    ANTHROPIC_API_KEY: "stand-in",
    ANTHROPIC_API_URL: `http://127.0.0.1:${MODEL_PORT}`,
    S3_ENDPOINT: "http://localhost:9000",
    S3_ACCESS_KEY: "minioadmin",
    S3_SECRET_KEY: "minioadmin",
  };
  await start(server, serverArgs, `${API}/healthz`, root, env);
  const [worker, workerArgs] = cargo(process.env.TRACKLET_E2E_WORKER, "worker", []) as [
    string,
    string[],
  ];
  await start(worker, workerArgs, null, root, env);
  run("bun", ["run", "build"], app);
  await start(
    "bunx",
    ["vite", "preview", "--host", "127.0.0.1", "--port", "4273", "--strictPort", "--bypass-lock"],
    WEB,
    app,
    { TRACKLET_API: API },
  );
}

// --- The made-up work ---------------------------------------------------------------------------

type Row = { id: string; [key: string]: unknown };

/** Fills the seeded workspace with a few issues a reader can follow. Returns one to delete. */
async function fill(page: Page): Promise<string> {
  const api = async (method: string, path: string, data?: unknown) => {
    const answer = await page.request.fetch(`${WEB}/api/web${path}`, {
      method,
      data,
      headers: { "x-tracklet-web": "1" },
    });
    if (!answer.ok()) throw new Error(`${method} ${path}: ${await answer.text()}`);
    return answer.json();
  };
  const session = await api("GET", "/session");
  const ws: string = session.workspaces[0].id;
  const me: string = session.account.id;
  const records = `/workspaces/${ws}/records`;
  const write = (writes: unknown[]) => api("POST", records, { writes });
  const listed = await api("GET", `${records}?of=project,cycle,team,label,workflow_state,user`);
  const [projects, cycles, teams, labels, states, users] = listed.listings.map(
    (l: { rows: Row[] }) => l.rows,
  ) as [Row[], Row[], Row[], Row[], Row[], Row[]];
  const team = teams.find((t) => t.key === "ENG") as Row;
  const people = [me, ...users.filter((u) => u.id !== me && u.kind !== 1).map((u) => u.id)];
  const today = Math.floor(Date.now() / 86_400_000);
  const change = (model: string, id: string, fields: object) => ({
    action: "update",
    model,
    id,
    fields,
  });

  const plans = [
    { name: "Faster exports", state: 1, health: 0, start: -30, target: 20 },
    { name: "Offline mode", state: 1, health: 1, start: -12, target: 45 },
    { name: "New onboarding", state: 0, health: 0, start: 8, target: 60 },
    { name: "Billing cleanup", state: 2, health: 0, start: -70, target: -6 },
  ];
  await write([
    change("workspace", ws, { name: "Harbor Studio" }),
    ...projects.map((project, i) => {
      const plan = plans[i];
      return plan
        ? change("project", project.id, {
            name: plan.name,
            summary: "",
            state: plan.state,
            lead_id: people[i],
            start_date: today + plan.start,
            target_date: today + plan.target,
          })
        : { action: "delete", model: "project", id: project.id };
    }),
  ]);
  const kept = projects.slice(0, plans.length);
  await write(
    kept.map((project, i) => ({
      action: "insert",
      model: "project_update",
      fields: {
        project_id: project.id,
        author_id: me,
        health: plans[i]?.health ?? 0,
        body: "Weekly check-in.",
        created_at: Date.now(),
      },
    })),
  );
  await write(
    kept.map((project) => ({
      action: "insert",
      model: "project_team",
      fields: { project_id: project.id, team_id: team.id },
    })),
  );
  // The seeded cycles are long past: the third becomes the one under way.
  await write(
    cycles
      .filter((cycle) => cycle.team_id === team.id)
      .map((cycle) => {
        const from = today - 6 + (Number(cycle.number) - 3) * 14;
        return change("cycle", cycle.id, { starts_at: from, ends_at: from + 13 });
      }),
  );
  const current = cycles.find((c) => c.team_id === team.id && c.number === 3) as Row;

  const state = (name: string) =>
    states.find((s) => s.team_id === team.id && s.name === name)?.id as string;
  const label = (name: string) => labels.find((l) => l.name === name)?.id as string;
  // title, state, priority, project, label, person
  const issues: [string, string, number, number, string, number][] = [
    ["Old test issue, safe to remove", "Backlog", 4, -1, "research", 0],
    ["Choose what a first visit shows", "Backlog", 3, 2, "design", 3],
    ["Import dates from a spreadsheet", "Backlog", 0, -1, "feature", 4],
    ["Keep edits made without a connection", "Todo", 2, 1, "feature", 1],
    ["Show which changes are still waiting", "Todo", 3, 1, "design", 2],
    ["Write the invite email", "Todo", 3, 2, "docs", 5],
    ["Sum invoices in one currency", "Todo", 2, 3, "bug", 4],
    ["Stream large exports row by row", "In Progress", 1, 0, "performance", 0],
    ["Retry a failed upload", "In Progress", 2, 1, "bug", 2],
    ["Progress bar while exporting", "In Progress", 3, 0, "improvement", 1],
    ["Count rows before exporting", "Done", 3, 0, "performance", 3],
    ["Remove the unused plan table", "Done", 4, 3, "infra", 0],
    ["Cache the list of projects", "Done", 2, -1, "performance", 5],
  ];
  const made: string[] = [];
  for (const [title, status, priority, project, tag, person] of issues) {
    const issue = await api("POST", `/workspaces/${ws}/issues`, {
      team_id: team.id,
      title,
      state_id: state(status),
      priority,
      project_id: kept[project]?.id ?? null,
      label_ids: [label(tag)],
      assignee_id: people[person],
      cycle_id: status === "Backlog" ? null : current.id,
    });
    made.push(issue.identifier ?? `ENG-${made.length + 1}`);
  }
  return made[0] as string;
}

// --- The takes ----------------------------------------------------------------------------------

type Rect = Take["marks"][number]["rect"];

/** Records the window while `act` runs. The app draws no pointer here; the edit adds one. */
async function record(
  page: Page,
  act: (mark: (name: string, on?: Locator) => Promise<void>) => Promise<void>,
) {
  const frames: Take["frames"] = [];
  const marks: Take["marks"] = [];
  const cdp = await page.context().newCDPSession(page);
  cdp.on("Page.screencastFrame", ({ data, metadata, sessionId }) => {
    const file = join(work, `frame-${frames.length}.jpg`);
    writeFileSync(file, Buffer.from(data, "base64"));
    frames.push({ at: metadata.timestamp ?? Date.now() / 1000, file });
    void cdp.send("Page.screencastFrameAck", { sessionId });
  });
  await cdp.send("Page.startScreencast", {
    format: "jpeg",
    quality: 95,
    maxWidth: WIDE.width * 2,
    maxHeight: WIDE.height * 2,
  });
  // Chrome may leave out the last picture of an animation: a dot too faint to see keeps them coming.
  await page.evaluate(() => {
    const dot = document.body.appendChild(document.createElement("div"));
    dot.style.cssText = "position:fixed;right:0;bottom:0;width:1px;height:1px;background:#888";
    let odd = false;
    setInterval(() => {
      odd = !odd;
      dot.style.opacity = odd ? "0.01" : "0.02";
    }, 100);
  });
  await act(async (name, on) => {
    const box = on ? await on.boundingBox() : null;
    if (on && !box) throw new Error(`nothing to film: ${name}`);
    marks.push({ name, at: Date.now() / 1000, rect: (box ?? { x: 0, y: 0, ...WIDE }) as Rect });
  });
  await cdp.send("Page.stopScreencast");
  await cdp.detach();
  return { frames, marks };
}

// --- Videos made of steps -----------------------------------------------------------------------

/** One thing done on screen: what is said, where the camera looks, and what is done. */
type Step = {
  say: string;
  /** What is clicked. Without it the step is a key press or typing, given by `act`. */
  on?: Locator;
  act?: () => Promise<unknown>;
  /** What the camera holds while doing it, and afterwards where the result is elsewhere. */
  look?: Locator;
  shows?: Locator;
  /** Seconds the action takes in the video, for typing. */
  takes?: number;
  /** Seconds the result stays. */
  stays?: number;
  /** Waited for before the step is over. */
  until?: Locator;
};

type Shown = Step & { rect?: Rect; lookAt?: Rect; showsAt?: Rect };

const centre = (r: Rect) => ({ x: r.x + r.width / 2, y: r.y + r.height / 2 });

async function box(target: Locator | undefined) {
  if (!target) return undefined;
  const found = await target.boundingBox();
  if (!found) throw new Error(`nothing to film: ${target}`);
  return found;
}

/** Where the camera stands to hold `rect`: never past the window's sides, unless it holds it all. */
function view(rect: Rect | undefined, tight: number, loose: number, aspect: number): number[] {
  if (!rect) return aspect > 1 ? [640, 400, 1440] : [640, 400, loose];
  const width = Math.min(Math.max(rect.width + 80, (rect.height + 80) * aspect, tight), loose);
  const height = width / aspect;
  const at = centre(rect);
  const hold = (v: number, size: number, max: number, extra = 0) =>
    size >= max ? max / 2 : Math.min(Math.max(v, size / 2), max - size / 2 + extra);
  // A little below the window too, so what is at its foot clears the caption.
  // What is wider than the view is read from its left.
  const x = rect.width > width ? rect.x + width / 2 - 16 : at.x;
  return [hold(x, width, WIDE.width), hold(at.y, height, WIDE.height, height * 0.12), width];
}

async function film(page: Page, name: string, steps: Step[]) {
  const shown: Shown[] = [];
  const take = await record(page, async (mark) => {
    await page.waitForTimeout(800);
    for (const [i, step] of steps.entries()) {
      const rect = await box(step.on);
      const lookAt = await box(step.look);
      await mark(`${i}`);
      await page.waitForTimeout(500);
      if (step.act) await step.act();
      if (step.on) await step.on.click();
      await mark(`${i}:did`);
      await step.until?.waitFor();
      await page.waitForTimeout(1300);
      await mark(`${i}:after`);
      shown.push({ ...step, rect, lookAt, showsAt: await box(step.shows) });
      await page.waitForTimeout(600);
    }
  });
  return { take, edit: stepsEdit(shown), name };
}

function stepsEdit(steps: Shown[]): Edit {
  const edit: Edit = {
    length: 0,
    poster: 0,
    time: [],
    captions: [],
    clicks: [],
    wide: [],
    narrow: [],
    pointer: [],
  };
  const wide = (r?: Rect) => view(r, 760, 1440, 1.6);
  const narrow = (r?: Rect) => view(r, 460, 820, 1);
  let t = 0;
  let camera = { wide: wide(), narrow: narrow(steps[0]?.lookAt) };
  let pointer = [760, 620];
  edit.wide.push([0, ...camera.wide]);
  edit.narrow.push([0, ...camera.narrow]);
  edit.pointer.push([0, ...pointer]);
  for (const [i, step] of steps.entries()) {
    const aim = { wide: wide(step.lookAt), narrow: narrow(step.lookAt) };
    edit.wide.push([t + 0.15, ...camera.wide], [t + 0.95, ...aim.wide]);
    edit.narrow.push([t + 0.15, ...camera.narrow], [t + 0.95, ...aim.narrow]);
    camera = aim;
    const to = step.rect ? Object.values(centre(step.rect)) : pointer;
    edit.pointer.push([t + 0.2, ...pointer], [t + 1.0, ...to]);
    pointer = to;
    const did = t + 1.15 + (step.takes ?? 0.1);
    edit.time.push(
      [t, `${i}`, -0.2],
      [t + 1.1, `${i}`, 0.45],
      [did, `${i}:did`, 0],
      [did + 0.9, `${i}:after`, 0],
    );
    if (step.on) edit.clicks.push(t + 1.1);
    if (step.shows) {
      const next = { wide: wide(step.showsAt), narrow: narrow(step.showsAt) };
      edit.wide.push([did + 0.2, ...camera.wide], [did + 1.0, ...next.wide]);
      edit.narrow.push([did + 0.2, ...camera.narrow], [did + 1.0, ...next.narrow]);
      camera = next;
    }
    const end = did + 0.9 + (step.stays ?? 0.7);
    edit.captions.push([t + 0.15, end - 0.05, step.say]);
    if (i === steps.length - 1) edit.poster = end - 0.4;
    t = end;
  }
  // Back to where it began, so the loop has no jump of the camera.
  edit.time.push([t + 0.8, `${steps.length - 1}:after`, 0.4]);
  edit.wide.push([t, ...camera.wide], [t + 0.8, ...wide()]);
  edit.narrow.push([t, ...camera.narrow], [t + 0.8, ...narrow(steps[0]?.lookAt)]);
  edit.length = Math.round((t + 0.8) * 10) / 10;
  return edit;
}

async function open(page: Page, path: string) {
  await page.goto(`${WEB}${path}`);
  await page.getByRole("navigation", { name: "Main" }).waitFor();
  await page.waitForTimeout(1500);
}

async function plan(page: Page) {
  await open(page, "/demo/team/ENG");
  const nav = page.getByRole("navigation", { name: "Main" });
  const main = page.getByRole("main");
  const options = page.getByRole("dialog");
  const display = page.getByRole("button", { name: "Display" });
  return film(page, "plan", [
    { say: "The team's work as a list.", on: display, shows: options, stays: 0.4 },
    {
      say: "Or as a board.",
      on: options.getByRole("button", { name: "Board" }),
      look: options,
      stays: 0.3,
    },
    {
      say: "Every project, its health and progress.",
      act: () => page.keyboard.press("Escape"),
      on: nav.getByRole("link", { name: "Projects" }).first(),
      shows: main,
      stays: 1.4,
    },
    {
      say: "Each team runs in cycles.",
      on: nav.getByText("Engineering", { exact: true }),
      look: nav,
      stays: 0.1,
    },
    {
      say: "What this cycle holds, and how far it is.",
      on: nav.getByRole("link", { name: "Cycles" }).first(),
      look: nav,
      shows: main,
      stays: 1.8,
    },
  ]);
}

async function write(page: Page) {
  await open(page, "/demo/team/ENG");
  // The app's notice after creating has no background (a bug of its own): it is left out.
  await page.addStyleTag({ content: "[data-sonner-toaster] { display: none }" });
  const main = page.getByRole("main");
  const dialog = page.getByRole("dialog").first();
  const title = "Export a board as a spreadsheet";
  const row = page.getByText(title, { exact: true });
  return film(page, "write", [
    {
      say: "Start a new issue.",
      on: page.getByRole("button", { name: /^New issue/ }).first(),
      shows: dialog,
      stays: 0.2,
    },
    {
      say: "A title, a few lines, a checklist.",
      look: dialog,
      takes: 3.4,
      stays: 0.2,
      act: async () => {
        await dialog.getByLabel("Issue title").pressSequentially(title, { delay: 35 });
        await dialog.locator("[contenteditable=true]").last().click();
        await page.keyboard.type("People want their numbers outside Tracklet.\n", { delay: 25 });
        await page.keyboard.type("[] Keep the column order\n", { delay: 25 });
        await page.keyboard.type("Include archived issues on request", { delay: 25 });
      },
    },
    {
      say: "Create it.",
      on: dialog.getByRole("button", { name: "Create issue" }),
      look: dialog,
      shows: main,
      until: row,
      stays: 0.4,
    },
    { say: "There it is. Open it.", on: row, look: main, stays: 0.6 },
    {
      say: "Tick things off as you go.",
      on: page.getByRole("checkbox").first(),
      look: page.getByText("Include archived issues on request", { exact: true }),
      stays: 1.6,
    },
  ]);
}

async function move(page: Page) {
  await open(page, "/demo/team/ENG");
  await page
    .getByRole("link", { name: /Retry a failed upload/ })
    .first()
    .click();
  await page.waitForTimeout(1500);
  const menu = page.getByRole("dialog");
  const properties = page.getByRole("complementary", { name: "Properties" });
  // As in `write`: the app's notices have no background.
  await page.addStyleTag({ content: "[data-sonner-toaster] { display: none }" });
  return film(page, "move", [
    {
      say: "Press ⌘K on any issue.",
      act: () => page.keyboard.press("ControlOrMeta+k"),
      shows: menu,
      stays: 0.5,
    },
    {
      say: "Pick what to do.",
      on: page.getByRole("option", { name: /^Change status/ }),
      look: menu,
      stays: 0.3,
    },
    {
      say: "Choose the new status.",
      on: page.getByRole("option", { name: /^Done/ }),
      look: menu,
      shows: properties.getByText("Done", { exact: true }),
      stays: 1,
    },
    {
      say: "Changed your mind? ⌘Z takes it back.",
      act: () => page.keyboard.press("ControlOrMeta+z"),
      look: properties.getByText("Done", { exact: true }),
      until: properties.getByText("In Progress", { exact: true }),
      stays: 1.6,
    },
  ]);
}

async function delegate(page: Page, doomed: string): Promise<Take> {
  await page.goto(`${WEB}/demo/agent`);
  const box = page.getByRole("textbox", { name: "Message the agent" });
  await box.waitFor();
  await page.waitForTimeout(1500);
  return record(page, async (mark) => {
    await page.waitForTimeout(600);
    await box.click();
    await mark("type", box);
    await box.pressSequentially(
      `File a bug: exports time out on large boards. Then delete ${doomed}.`,
      {
        delay: 45,
      },
    );
    await page.waitForTimeout(500);
    const send = page.getByRole("button", { name: "Send" });
    await mark("send", send);
    await send.click();
    await mark("sent");
    const approve = page.getByRole("button", { name: "Approve", exact: true });
    await approve.waitFor();
    await page.waitForTimeout(900);
    await mark("asks", approve);
    await page.waitForTimeout(2500);
    await mark("approve", approve);
    await approve.hover();
    await page.waitForTimeout(200);
    await approve.click();
    await mark("approved");
    await page.getByText(/Filed the export bug/).waitFor();
    await page.waitForTimeout(1500);
    await mark("done", page.getByText(/Filed the export bug/));
    await page.waitForTimeout(1000);
  });
}

/** The delegate video's edit, set by hand. */
function delegateEdit(take: Take): Edit {
  const rect = (name: string) => {
    const found = take.marks.find((m) => m.name === name);
    if (!found) throw new Error(`no mark ${name}`);
    return found.rect;
  };
  const whole = { x: 640, y: 400 };
  const type = centre(rect("type"));
  const asks = rect("asks");
  // The approval card stands above and to the right of its button.
  const card = { x: asks.x + 230, y: asks.y - 40 };
  const done = rect("done");
  const answer = { x: done.x + 260, y: done.y - 130 };
  const send = centre(rect("send"));
  const approve = centre(asks);
  return {
    length: 14,
    poster: 8.4,
    time: [
      [0, "type", -0.4],
      [0.8, "type", 0],
      [3.6, "send", -0.2],
      [4.3, "send", 0],
      [4.7, "sent", 0.3],
      [6.2, "asks", 0],
      [9.0, "approve", -0.4],
      [9.6, "approve", 0.1],
      [10.0, "approved", 0.1],
      [11.6, "done", 0],
      [14.0, "done", 0.8],
    ],
    captions: [
      [0.3, 4.4, "Ask in plain words."],
      [5.0, 6.6, "It files the bug."],
      [6.9, 9.7, "Deleting waits for your yes."],
      [11.0, 13.6, "Done. The new issue is one Undo away."],
    ],
    clicks: [4.25, 9.55],
    wide: [
      [0, whole.x, whole.y, 1440],
      [0.5, whole.x, whole.y, 1440],
      [1.6, type.x, type.y, 820],
      [4.3, type.x, type.y, 820],
      [5.4, whole.x, whole.y, 1360],
      [6.2, whole.x, whole.y, 1360],
      [7.4, card.x, card.y, 720],
      [10.2, card.x, card.y, 720],
      [11.4, answer.x, answer.y, 960],
      [12.8, answer.x, answer.y, 960],
      [14, whole.x, whole.y, 1440],
    ],
    narrow: [
      [0, type.x, type.y, 700],
      [4.3, type.x, type.y, 700],
      [5.4, answer.x, answer.y, 620],
      [6.2, answer.x, answer.y, 620],
      [7.2, asks.x + 225, asks.y - 40, 540],
      [10.2, asks.x + 225, asks.y - 40, 540],
      [11.4, answer.x, answer.y, 620],
      [14, answer.x, answer.y, 620],
    ],
    pointer: [
      [0, type.x + 80, type.y + 150],
      [3.3, type.x + 80, type.y + 150],
      [4.15, send.x, send.y],
      [4.8, send.x, send.y],
      [6.4, approve.x + 150, approve.y + 40],
      [8.6, approve.x + 150, approve.y + 40],
      [9.4, approve.x, approve.y],
      [10.4, approve.x, approve.y],
      [11.6, approve.x + 420, approve.y + 200],
    ],
  };
}

// --- Run ----------------------------------------------------------------------------------------

let doomed = "";
const model = standInModel(MODEL_PORT, () => doomed, 900);
try {
  await services();
  mkdirSync(out, { recursive: true });
  const browser = await chromium.launch({
    channel: "chromium",
    args: ["--force-device-scale-factor=2"],
  });
  const context = await browser.newContext({
    viewport: WIDE,
    deviceScaleFactor: 2,
    colorScheme: "dark",
    locale: "en-US",
  });
  const page = await context.newPage();
  page.setDefaultTimeout(15_000);
  await page.goto(`${WEB}/sign-in`);
  await page.getByLabel("Email address").fill("ada0@demo.test");
  await page.getByRole("button", { name: /development server/ }).click();
  await page.getByRole("navigation", { name: "Main" }).waitFor();
  doomed = await fill(page);
  // FILM=plan,move films only those.
  const wanted = (process.env.FILM ?? "plan,write,delegate,move").split(",");
  const scenes = {
    plan: () => plan(page),
    write: () => write(page),
    delegate: async () => {
      const take = await delegate(page, doomed);
      return { take, edit: delegateEdit(take), name: "delegate" };
    },
    move: () => move(page),
  };
  for (const [name, scene] of Object.entries(scenes)) {
    if (!wanted.includes(name)) continue;
    const { take, edit } = await scene();
    await cut(browser, take, edit, { out, name, site });
  }
  await browser.close();
} finally {
  model.close();
  for (const child of started) if (child.pid) process.kill(-child.pid);
  spawnSync("docker", ["rm", "-f", TEMPORAL, NATS]);
  rmSync(work, { recursive: true, force: true });
}
