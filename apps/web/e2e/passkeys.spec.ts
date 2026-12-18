/** Passkeys, with the browser's own virtual authenticator standing in for a fingerprint. */
import { expect, type Page } from "@playwright/test";
import { mailTo } from "./mail";
import { test, unique } from "./support";

// A passkey belongs to a name: an address made of numbers cannot have one.
test.use({ baseURL: "http://localhost:4173" });

async function authenticator(page: Page) {
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("WebAuthn.enable");
  await cdp.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
}

test("a passkey is offered after the first sign-in, signs in alone, and is removed", async ({
  page,
  request,
}) => {
  await authenticator(page);
  const email = `${unique("passkey").replaceAll(" ", "-")}@demo.test`;
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: "Continue with email" }).click();
  const code = await mailTo(request, email, /^\s*(\d{6})\s*$/m);
  await page.getByLabel("Sign-in code").fill(code);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await page.getByLabel("Workspace name").fill(unique("Keys"));
  await page.getByLabel("First team").fill("Core");
  await page.getByRole("button", { name: "Create workspace" }).click();

  const offer = page.getByRole("dialog", { name: "Sign in faster next time" });
  await offer.getByRole("button", { name: "Create a passkey" }).click();
  await expect(offer).toBeHidden();

  const slug = new URL(page.url()).pathname.split("/")[1];
  await page.goto(`/${slug}/settings/profile`);
  const section = page.getByRole("region", { name: "Passkeys" });
  const name = section.getByLabel("Passkey name");
  await expect(name).toHaveValue(/ on /);
  await name.fill("Laptop");
  const renamed = page.waitForResponse(
    (r) => r.request().method() === "PATCH" && r.url().includes("/api/web/passkeys/"),
  );
  await name.press("Enter");
  // Reloading before the answer would cancel the change.
  expect((await renamed).ok()).toBe(true);
  await page.reload();
  await expect(name).toHaveValue("Laptop");

  await page.getByRole("button", { name: "Sign out" }).click();
  await page.getByRole("button", { name: "Sign in with a passkey" }).click();
  await expect(page.getByRole("navigation", { name: "Main" })).toBeVisible();

  // Removing the passkey this session was opened with ends it.
  await page.goto(`/${slug}/settings/profile`);
  await section.getByRole("button", { name: "Remove" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
  await expect(page).toHaveURL(/\/sign-in/);
});
