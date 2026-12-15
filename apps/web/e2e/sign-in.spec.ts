import { expect } from "@playwright/test";
import { mailTo } from "./mail";
import { test, unique } from "./support";

const address = () => `${unique("e2e").replaceAll(" ", "-")}@demo.test`;
const CODE = /^\s*(\d{6})\s*$/m;

test("signing in with the mailed code returns to the page asked for", async ({ page, request }) => {
  const email = address();
  await page.goto("/demo/projects");
  await expect(page).toHaveURL(/\/sign-in\?next=/);
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: "Continue with email" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
  const code = await mailTo(request, email, CODE);

  const wrong = code === "000000" ? "111111" : "000000";
  await page.getByLabel("Sign-in code").fill(wrong);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await expect(page.getByRole("alert")).toContainText("This code is wrong or has expired");
  await page.getByLabel("Sign-in code").fill(code);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  // A new address belongs to no workspace, so the page asked for does not exist for them.
  await expect(page).toHaveURL(/\/demo\/projects/);

  const cookie = (await page.context().cookies()).find((c) => c.name === "tl_session");
  expect(cookie).toMatchObject({ httpOnly: true, sameSite: "Lax", path: "/api/web" });
});

test("the mailed link signs in, and a newcomer makes a workspace", async ({ page, request }) => {
  const email = address();
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: "Continue with email" }).click();
  const token = await mailTo(request, email, /\/auth\/open\?from=web#(ml_[A-Za-z0-9_-]+)/);

  // What the server's page opens, on this origin.
  await page.goto(`/#/auth/${token}`);
  await expect(page.getByText(`Sign in as ${email}?`)).toBeVisible();
  expect(page.url()).not.toContain(token);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();

  await expect(page.getByRole("heading", { name: "Create a workspace" })).toBeVisible();
  const name = unique("Fresh");
  await page.getByLabel("Workspace name").fill(name);
  await page.getByLabel("First team").fill("Core");
  await page.getByRole("button", { name: "Create workspace" }).click();
  await expect(page.getByRole("heading", { name: "My issues" })).toBeVisible();
  await expect(page.getByRole("link", { name: "Issues", exact: true })).toBeVisible();
});
