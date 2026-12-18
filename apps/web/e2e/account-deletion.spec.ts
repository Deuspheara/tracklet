import { type Browser, expect, type Page } from "@playwright/test";
import { mailTo } from "./mail";
import { send, signIn, test, unique, workspace } from "./support";

/** A new person, signed in with the development shortcut, in a browser of their own. */
async function newcomer(browser: Browser, name: string) {
  const email = `${unique(name).replaceAll(" ", "-").toLowerCase()}@demo.test`;
  const context = await browser.newContext();
  const page = await context.newPage();
  await page.goto("/sign-in");
  await page.getByLabel("Email address").fill(email);
  await page.getByRole("button", { name: /development server/ }).click();
  await expect(page.getByRole("heading", { name: "Create a workspace" })).toBeVisible();
  return { email, page, close: () => context.close() };
}

/** `who` joins the workspace `ws` (team `team`), invited by the person signed in on `by`. */
async function join(by: Page, ws: string, team: string, who: { email: string; page: Page }) {
  const invited = await send(by, "POST", `/core/workspaces/${ws}/invitations`, {
    email: who.email,
    role: 1,
    team_id: team,
  });
  await send(who.page, "POST", "/core/invitations/accept", { token: invited.token });
}

const toDeletion = async (page: Page, slug: string) => {
  await page.goto(`/${slug}/settings/profile`);
  await page.getByRole("link", { name: "Delete account…" }).click();
  // Only the deletion page has this section: Profile also has a "Delete account" heading, and
  // both pages can be on screen for a moment while the route changes.
  await expect(page).toHaveURL(new RegExp(`/${slug}/settings/delete-account$`));
  await expect(page.getByRole("region", { name: "What is deleted" })).toBeVisible();
};

test("a member deletes their account with the mailed code and is signed out", async ({
  browser,
  page,
}) => {
  await signIn(page);
  const { ws, slug, team } = await workspace(page);
  const guest = await newcomer(browser, "Leaving");
  await join(page, ws, team.id, guest);

  await toDeletion(guest.page, slug);
  const fate = guest.page.getByRole("region", { name: "Your workspaces" });
  await expect(fate.getByText("You leave it. What you wrote stays.")).toBeVisible();
  await expect(guest.page.getByText(/shown as written by “Deleted user”/)).toBeVisible();
  await guest.page.screenshot({ path: "screens/delete-account-dark.png", fullPage: true });

  await guest.page.getByRole("button", { name: "Send code" }).click();
  const code = await mailTo(
    guest.page.request,
    guest.email,
    /delete your Tracklet account is:\s+(\d{6})/,
  );
  const field = guest.page.getByLabel("Deletion code");
  await field.fill(code === "000000" ? "111111" : "000000");
  await guest.page.getByRole("button", { name: "Delete account" }).click();
  await expect(guest.page.getByRole("alert")).toContainText("wrong or has expired");

  await field.fill(code);
  await guest.page.getByRole("button", { name: "Delete account" }).click();
  await expect(guest.page).toHaveURL(/\/sign-in$/);
  const session = await guest.page.request.get("/api/web/session");
  expect(session.status()).toBe(401);
  await guest.close();
});

test("a workspace of one is ticked to go, and one without another owner stops the deletion", async ({
  browser,
}) => {
  const owner = await newcomer(browser, "Owner");
  const slug = unique("solo").replaceAll(" ", "-").toLowerCase().slice(0, 30);
  const made = await send(owner.page, "POST", "/core/workspaces", {
    name: "Solo",
    slug,
    team_name: "Only",
    team_key: "ONL",
  });

  await toDeletion(owner.page, slug);
  const fate = owner.page.getByRole("region", { name: "Your workspaces" });
  await expect(
    fate.getByText(/are deleted with your account, including what former members added there/),
  ).toBeVisible();
  // It goes with the account (TRK-195), once it is ticked.
  await expect(owner.page.getByRole("status")).toContainText("Tick each workspace");
  await expect(owner.page.getByRole("button", { name: "Send code" })).toBeDisabled();
  await fate.getByRole("checkbox", { name: "Delete Solo with my account" }).check();
  await expect(owner.page.getByRole("status")).toHaveCount(0);
  await expect(owner.page.getByRole("button", { name: "Send code" })).toBeEnabled();

  // Someone joins: now another owner is needed first.
  const other = await newcomer(browser, "Joining");
  await join(owner.page, made.id, made.team_id, other);
  await owner.page.reload();
  await expect(fate.getByText(/only owner and 1 other person is in it/)).toBeVisible();
  await expect(owner.page.getByRole("status")).toContainText("another member owner");
  await fate.getByRole("link", { name: "Choose another owner" }).click();
  await expect(owner.page).toHaveURL(new RegExp(`/${slug}/settings/members$`));
  await other.close();
  await owner.close();
});
