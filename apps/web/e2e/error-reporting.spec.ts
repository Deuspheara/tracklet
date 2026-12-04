import { expect, type Page, type Request } from "@playwright/test";
import { send, signIn, test, workspace } from "./support";

/**
 * The real SDK, set up as the app sets it up, in a real browser: what leaves for Sentry is only
 * what `filter.ts` lets through. The server is told to have a DSN, and reports are caught on
 * their way to it.
 */
async function reporting(page: Page) {
  const reports: string[] = [];
  await page.route("**/api/web/error-reporting", (route) =>
    route.fulfill({ json: { dsn: "http://publickey@127.0.0.1:9/42", environment: "e2e" } }),
  );
  await page.route("**/api/web/errors", async (route) => {
    reports.push(route.request().postDataBuffer()?.toString("utf8") ?? "");
    await route.fulfill({ status: 200, body: "" });
  });
  return reports;
}

const sentTo = (request: Request) => request.url().endsWith("/api/web/errors");

// The error these tests throw on purpose.
test.use({ expectedErrors: [/Lost "Salary review"/] });

test("a report leaves with the screen's pattern and nothing personal", async ({ page }) => {
  const reports = await reporting(page);
  await signIn(page);
  const { ws, team } = await workspace(page);
  const title = "Salary review for ada@example.test";
  const issue = await send(page, "POST", `/workspaces/${ws}/issues`, { team_id: team.id, title });
  await page.goto(`/demo/issue/${issue.identifier}?view=secret#link=secret-token`);
  await expect(page.getByText(title).first()).toBeVisible();

  const sent = page.waitForRequest(sentTo);
  await page.evaluate(() => {
    setTimeout(() => {
      throw new TypeError('Lost "Salary review" of ada@example.test, key tl_0123456789abcdefGHIJ');
    });
  });
  const request = await sent;
  expect(request.headers()["x-tracklet-web"]).toBe("1");
  const report = request.postDataBuffer()?.toString("utf8") ?? "";
  await expect.poll(() => reports.length).toBe(1);

  const origin = new URL(page.url()).origin;
  expect(report).toContain(`"url":"${origin}/$slug/issue/$identifier"`);
  expect(report).toContain('Lost \\"[text]\\" of [email], key [token]');
  expect(report).toContain('"handled":false');
  expect(report).toContain('"environment":"e2e"');
  expect(report).toMatch(/"release":"tracklet-web@[^"+]+\+\d+"/);
  for (const secret of [
    "ada@",
    "Salary",
    "tl_0123",
    issue.identifier,
    "/demo/",
    "secret",
    "tl_session",
  ]) {
    expect(report).not.toContain(secret);
  }
  expect(report).not.toContain('breadcrumbs":[{');
});

test("refused requests are not reported", async ({ page }) => {
  const reports = await reporting(page);
  await signIn(page);
  await page.goto("/demo/issue/NOPE-999999");
  await expect(page.getByText(/no such|not found|went wrong/i).first()).toBeVisible();
  // Give a report the time it would take.
  await page.waitForTimeout(1000);
  expect(reports).toEqual([]);
});

test("without a DSN the reporter is never loaded and nothing is sent", async ({ page }) => {
  // The test server has no SENTRY_WEB_DSN: its own answer is used.
  const loaded: string[] = [];
  page.on("request", (request) => {
    if (/\/assets\/sentry-[^/]*\.js$/.test(request.url()) || sentTo(request)) {
      loaded.push(request.url());
    }
  });
  const said = page.waitForResponse("**/api/web/error-reporting");
  await signIn(page);
  expect(await (await said).json()).toMatchObject({ dsn: null });
  await page.evaluate(() => {
    setTimeout(() => {
      throw new TypeError('Lost "Salary review" while no one listens');
    });
  });
  // Give a report the time it would take.
  await page.waitForTimeout(1000);
  expect(loaded).toEqual([]);
});
