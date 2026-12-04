import { test as base, expect, type Page, type Request } from "@playwright/test";

export const OWNER = "ada0@demo.test";
export const SLUG = "demo";

/**
 * Every test fails on an error the page logs or throws, except those it says it causes itself
 * (`test.use({ expectedErrors: [/.../] })`).
 */
export const test = base.extend<{ clean: undefined; expectedErrors: RegExp[] }>({
  expectedErrors: [[], { option: true }],
  clean: [
    async ({ page, expectedErrors }, use) => {
      const problems: string[] = [];
      const note = (text: string) => {
        if (!expectedErrors.some((expected) => expected.test(text))) problems.push(text);
      };
      page.on("pageerror", (error) => note(error.message));
      page.on("console", (message) => {
        // The browser logs refused requests by itself; the tests that expect them check the page.
        if (message.type() === "error" && !message.text().startsWith("Failed to load resource")) {
          note(message.text());
        }
      });
      await use(undefined);
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
});

export async function signIn(page: Page, email = OWNER) {
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: /development server/ }).click();
  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();
}

/** The workspace id and a team of the signed-in person, from the app's own API. */
export async function workspace(page: Page) {
  const session = await (await page.request.get("/api/web/session")).json();
  const ws: string = session.workspaces[0].id;
  const slug: string = session.workspaces[0].slug;
  const directory = await (await page.request.get(`/api/web/workspaces/${ws}/directory`)).json();
  const team = directory.teams.find((t: { key: string }) => t.key === "ENG");
  return { ws, slug, directory, team };
}

/** A write made "by someone else": straight to the API with this browser's cookie. */
export async function send(page: Page, method: string, path: string, data?: unknown) {
  const response = await page.request.fetch(`/api/web${path}`, {
    method,
    data,
    headers: { "x-tracklet-web": "1" },
  });
  expect(response.ok(), `${method} ${path}: ${response.status()} ${await response.text()}`).toBe(
    true,
  );
  return response.json();
}

/** The layout is the first of the display options. */
export async function showAsBoard(page: Page) {
  await page.getByRole("button", { name: "Display" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Board" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog")).toHaveCount(0);
}

export const unique = (label: string) => `${label} ${Date.now().toString(36)}`;

/** The requests the page has made of the web API, as `METHOD /path` with ids left out. */
export function watch(page: Page, { full = false } = {}) {
  const seen: string[] = [];
  let last = Date.now();
  let open = 0;
  const ours = (r: Request) => new URL(r.url()).pathname.startsWith("/api/web");
  const stream = (r: Request) => r.url().endsWith("/events");
  page.on("request", (request) => {
    if (!ours(request)) return;
    const { pathname, search } = new URL(request.url());
    // `full` keeps ids and the query, to tell one request from another.
    const path = full
      ? `${pathname.replace("/api/web", "")}${decodeURIComponent(search)}`
      : pathname
          .replace("/api/web", "")
          .replace(/[0-9a-f]{8}-[0-9a-f-]{27,}/g, "…")
          .replace(/\/[A-Z]+-\d+/g, "/…");
    seen.push(`${request.method()} ${path}`);
    last = Date.now();
    if (!stream(request)) open += 1;
  });
  const done = (request: Request) => {
    if (!ours(request) || stream(request)) return;
    open -= 1;
    last = Date.now();
  };
  page.on("requestfinished", done);
  page.on("requestfailed", done);
  return {
    /** Wait until the page has asked for nothing for a while. */
    async quiet(ms = 1500) {
      await expect.poll(() => open <= 0 && Date.now() - last >= ms, { timeout: 30_000 }).toBe(true);
    },
    /** What was asked since the last call. */
    take: () => seen.splice(0),
  };
}

/** Say the tab was left or come back to, as the browser does. */
export async function hide(page: Page, hidden: boolean) {
  await page.evaluate(
    (to) => {
      Object.defineProperty(document, "visibilityState", {
        configurable: true,
        get: () => to,
      });
      document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
    },
    hidden ? "hidden" : "visible",
  );
}
