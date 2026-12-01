import { createHash } from "node:crypto";
import { expect } from "@playwright/test";
import { signIn, test } from "./support";

/** The server itself (the preview proxies only `/api`). */
const SERVER = "http://127.0.0.1:8097";
const VERIFIER = "an-end-to-end-verifier-of-enough-length-0123456789";
const CHALLENGE = createHash("sha256").update(VERIFIER).digest("base64url");

test("an app is connected on the consent screen and disconnected in settings", async ({ page }) => {
  await signIn(page);
  const name = `E2E helper ${Date.now().toString(36)}`;
  const back = "http://127.0.0.1:4173/oauth-done";
  // Where the app would take the code: answered here so the browser stays on this machine.
  await page.route(`${back}*`, (route) => route.fulfill({ body: "done" }));
  const registered = await page.request.post(`${SERVER}/oauth/register`, {
    data: { client_name: name, redirect_uris: [back] },
  });
  expect(registered.status()).toBe(201);
  const client: string = (await registered.json()).client_id;
  const authorize = await page.request.get(`${SERVER}/oauth/authorize`, {
    params: {
      response_type: "code",
      client_id: client,
      redirect_uri: back,
      code_challenge: CHALLENGE,
      code_challenge_method: "S256",
      scope: "read write",
      state: "e2e",
    },
    maxRedirects: 0,
  });
  expect(authorize.status()).toBe(303);
  const request = new URL(authorize.headers().location ?? "").searchParams.get("request");

  await page.goto(`/oauth/consent?request=${request}`);
  await expect(page.getByRole("heading", { name: `Connect ${name}` })).toBeVisible();
  await expect(page.getByText(/Nothing vouches for this app/)).toBeVisible();
  await page.getByRole("button", { name: "Connect" }).click();
  await page.waitForURL(/\/oauth-done\?/);
  const answer = new URL(page.url()).searchParams;
  expect(answer.get("state")).toBe("e2e");
  const tokens = await page.request.post(`${SERVER}/oauth/token`, {
    form: {
      grant_type: "authorization_code",
      code: answer.get("code") ?? "",
      redirect_uri: back,
      code_verifier: VERIFIER,
      client_id: client,
    },
  });
  expect(tokens.ok()).toBe(true);
  const access: string = (await tokens.json()).access_token;
  const auth = { Authorization: `Bearer ${access}` };
  expect((await page.request.get(`${SERVER}/api/v1/teams`, { headers: auth })).status()).toBe(200);

  await page.goto("/demo/settings/connected-apps");
  const row = page.getByRole("listitem").filter({ hasText: name });
  await expect(row).toBeVisible();
  await row.getByRole("button", { name: "Disconnect" }).click();
  await page.getByRole("button", { name: "Disconnect" }).last().click();
  await expect(page.getByRole("listitem").filter({ hasText: name })).toHaveCount(0);
  expect((await page.request.get(`${SERVER}/api/v1/teams`, { headers: auth })).status()).toBe(401);
});
