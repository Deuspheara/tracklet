import { expect } from "@playwright/test";
import { signIn, test, unique } from "./support";

test.beforeEach(async ({ page }) => {
  await signIn(page);
});

test("a document is written, commented on, restored and reused", async ({ page }) => {
  const title = unique("Handbook");
  await page.goto("/demo/documents");
  await page.getByRole("button", { name: "New document" }).click();
  await expect(page).toHaveURL(/\/document\//);
  const name = page.getByRole("textbox", { name: "Document title" });
  await name.fill(title);
  await name.press("Enter");
  const body = page.getByRole("textbox", { name: "Document", exact: true });
  await body.click();
  await page.keyboard.type("We deploy on Fridays");
  await expect(page.getByText("Saving...")).toHaveCount(0);
  await page.getByRole("button", { name: "Follow document" }).click();
  await expect(page.getByRole("button", { name: "Stop following" })).toBeVisible();

  // A comment quotes the words it is about.
  await body.click();
  await page.keyboard.press("End");
  for (let i = 0; i < "Fridays".length; i++) await page.keyboard.press("Shift+ArrowLeft");
  await page.getByRole("button", { name: "Comment on selection" }).click();
  const comments = page.getByRole("complementary", { name: "Comments" });
  await expect(comments.locator("blockquote")).toHaveText("Fridays");
  await comments.getByRole("textbox", { name: "Comment on the passage" }).fill("Really?");
  await comments.getByRole("button", { name: "Send" }).click();
  await expect(comments.getByText("Really?")).toBeVisible();
  await comments.getByRole("textbox", { name: "Reply" }).fill("Mondays now");
  await comments.getByRole("button", { name: "Send" }).click();
  await expect(comments.getByText("Mondays now")).toBeVisible();
  await page.screenshot({ path: "screens/document-dark.png" });
  await comments.getByRole("button", { name: "Resolve" }).click();
  await expect(comments.getByText("Really?")).toHaveCount(0);
  await comments.getByRole("button", { name: "Show 1 resolved" }).click();
  await expect(comments.getByText("Really?")).toBeVisible();

  await page.getByRole("button", { name: "Version history" }).click();
  const history = page.getByRole("dialog");
  await expect(history.getByRole("list", { name: "Versions" })).toContainText("Ada Lovelace");
  await history.getByRole("button", { name: "Close" }).click();

  await page.reload();
  await expect(name).toHaveValue(title);
  await expect(body).toContainText("We deploy on Fridays");

  await page.getByRole("button", { name: "Document actions" }).click();
  // Leaving by the address bar would cut off a request still on its way.
  const marked = page.waitForResponse((r) => r.request().method() === "POST");
  await page.getByRole("menuitem", { name: "Use as a template" }).click();
  await marked;
  await page.goto("/demo/documents");
  await expect(page.getByRole("list", { name: "Templates" })).toContainText(title);
  await page.getByRole("button", { name: "New from a template" }).click();
  await page.getByRole("menuitem", { name: title }).click();
  await expect(body).toContainText("We deploy on Fridays");
  await page.getByRole("button", { name: "Document actions" }).click();
  await page.getByRole("menuitem", { name: "Archive document" }).click();
  await expect(page.getByText("Document archived")).toBeVisible();
});
