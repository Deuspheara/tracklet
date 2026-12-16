/** The page that signs the Mac app in through the browser. */
import { expect, type Page, type Request } from "@playwright/test";
import { mailTo } from "./mail";
import { test, unique } from "./support";

// A passkey belongs to a name: an address made of numbers cannot have one.
test.use({ baseURL: "http://localhost:4173" });

const CHALLENGE = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const shots = process.env.SHOTS;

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

test("the Mac app gets a code only after a click, through a passkey sign-in", async ({
  page,
  request,
}) => {
  await authenticator(page);
  const grants: Request[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith("/api/web/app-grants")) grants.push(r);
  });
  await page.route("**/api/web/app-grants", (route) =>
    route.fulfill({ json: { code: "one-time-code" } }),
  );
  const shot = async (name: string) => {
    if (!shots) return;
    for (const scheme of ["light", "dark"] as const) {
      await page.evaluate(
        (s) => document.documentElement.classList.toggle("dark", s === "dark"),
        scheme,
      );
      await page.screenshot({ path: `${shots}/${name}-${scheme}.png` });
    }
  };

  await page.goto("/connect-mac?challenge=too-short");
  await expect(page.getByRole("heading", { name: "This link does not work" })).toBeVisible();
  await shot("broken");

  const email = `${unique("mac").replaceAll(" ", "-")}@demo.test`;
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: "Continue with email" }).click();
  const code = await mailTo(request, email, /^\s*(\d{6})\s*$/m);
  await page.getByLabel("Sign-in code").fill(code);
  await page.getByRole("button", { name: "Sign in", exact: true }).click();
  await page.getByLabel("Workspace name").fill(unique("Mac"));
  await page.getByLabel("First team").fill("Core");
  await page.getByRole("button", { name: "Create workspace" }).click();
  const offer = page.getByRole("dialog", { name: "Sign in faster next time" });
  await offer.getByRole("button", { name: "Create a passkey" }).click();
  await expect(offer).toBeHidden();
  await page.context().clearCookies();

  await page.goto(`/connect-mac?challenge=${CHALLENGE}`);
  await expect(page).toHaveURL(/\/sign-in\?next=/);
  await page.getByRole("button", { name: "Sign in with a passkey" }).click();
  await expect(page).toHaveURL(new RegExp(`/connect-mac\\?challenge=${CHALLENGE}$`));
  await expect(page.getByText(email)).toBeVisible();
  await shot("ask");

  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("heading", { name: "Sign-in cancelled" })).toBeVisible();
  await shot("cancelled");
  expect(grants).toHaveLength(0);

  await page.reload();
  await page.getByRole("button", { name: "Sign in on this Mac" }).click();
  await expect(page.getByRole("link", { name: "Open the app again" })).toHaveAttribute(
    "href",
    "tracklet://signin/one-time-code",
  );
  await shot("done");
  expect(grants.map((r) => r.postDataJSON())).toEqual([{ challenge: CHALLENGE }]);
});
