import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import { afterEach, expect, test, vi } from "vitest";
import { ApiError } from "@/api/errors";
import { refused } from "@/features/files/upload";
import { ids } from "@/test/fixtures";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { size } from "./account";
import { AccountBillingPage } from "./account-billing-page";

vi.mock("@/features/shell/page-header", () => ({ PageHeader: () => null }));

const MB = 1024 * 1024;
const billing = {
  enabled: true,
  sells: true,
  sells_outside_eu: false,
  plan: false,
  plan_taxed: false,
  seat: false,
  credits_left: 1,
  monthly_credits: 0,
  storage_used_bytes: 512 * MB,
  storage_limit_bytes: 1024 * MB,
};
const assign = vi.fn();

function show(answer: Partial<typeof billing> = {}, teamSells = false) {
  vi.stubGlobal("location", { ...window.location, assign });
  server.use(http.get(api("/billing"), () => HttpResponse.json({ ...billing, ...answer })));
  server.use(
    http.get(api(`/billing/team/${ids.ws}`), () =>
      HttpResponse.json({ sells: teamSells, running: false, seats: 0, paid_seats: 0, holders: [] }),
    ),
  );
  render(
    <InWorkspace client={testClient()}>
      <AccountBillingPage />
    </InWorkspace>,
  );
  return userEvent.setup();
}

afterEach(() => {
  vi.unstubAllGlobals();
  assign.mockReset();
});

test("shows what is used and leaves for the provider's checkout page", async () => {
  const asked: unknown[] = [];
  server.use(
    http.post(api("/billing/checkout"), async ({ request }) => {
      // Named, so the provider brings the reader back to this workspace.
      expect(new URL(request.url).searchParams.get("workspace")).toBe(ids.ws);
      asked.push(await request.json());
      return HttpResponse.json({ url: "https://pay.test/c" });
    }),
  );
  const user = show();

  expect(await screen.findByText(/1 credit left/)).toBeInTheDocument();
  expect(screen.getByRole("meter", { name: "File storage" })).toHaveTextContent("512 MB of 1 GB");
  await user.click(await screen.findByRole("button", { name: "Get the plan" }));

  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/c"));
  expect(asked).toEqual([{ product: "plan" }]);
  // Nothing can be bought twice while the browser is on its way.
  expect(screen.getByRole("button", { name: "Buy credits" })).toBeDisabled();
});

test("asks where the buyer lives when that changes who sells, the EU chosen at first", async () => {
  const asked: unknown[] = [];
  server.use(
    http.post(api("/billing/checkout"), async ({ request }) => {
      asked.push(await request.json());
      return HttpResponse.json({ url: "https://pay.test/c" });
    }),
  );
  const user = show({ sells_outside_eu: true });

  expect(await screen.findByRole("radio", { name: "In the European Union" })).toBeChecked();
  expect(screen.queryByText(/tax/)).not.toBeInTheDocument();
  await user.click(screen.getByRole("radio", { name: "Outside the European Union" }));
  expect(screen.getByText(/a month, plus your country’s tax/)).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Get the plan" }));

  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/c"));
  expect(asked).toEqual([{ product: "plan", outside_eu: true }]);
});

test("sells credits to a buyer outside the EU the way they say they live", async () => {
  const asked: unknown[] = [];
  server.use(
    http.post(api("/billing/checkout"), async ({ request }) => {
      asked.push(await request.json());
      return HttpResponse.json({ url: "https://pay.test/c" });
    }),
  );
  const user = show({ sells_outside_eu: true, plan: true });

  // Subscribed: the question stands beside the payments.
  await user.click(await screen.findByRole("radio", { name: "Outside the European Union" }));
  await user.click(screen.getByRole("button", { name: "Buy credits" }));

  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/c"));
  expect(asked).toEqual([{ product: "credits", outside_eu: true }]);
});

test("tells a subscriber outside the EU that tax is added to their price", async () => {
  show({ sells_outside_eu: true, plan: true, plan_taxed: true });
  expect(await screen.findByText(/a month, plus your country’s tax/)).toBeInTheDocument();
  expect(screen.getByRole("radio", { name: "Outside the European Union" })).toBeChecked();
});

test("says nothing of tax to a subscriber in the EU", async () => {
  show({ sells_outside_eu: true, plan: true });
  expect(await screen.findByText("You have the plan")).toBeInTheDocument();
  expect(screen.queryByText(/plus your country’s tax/)).not.toBeInTheDocument();
});

test("asks nothing about where the buyer lives when everyone buys alike", async () => {
  show();
  expect(await screen.findByRole("button", { name: "Get the plan" })).toBeInTheDocument();
  expect(screen.queryByRole("radio")).not.toBeInTheDocument();
});

test("shows usage without buttons where nothing is sold", async () => {
  show({ sells: false, plan: true });
  expect(await screen.findByText("You have the plan")).toBeInTheDocument();
  expect(screen.queryByRole("button")).not.toBeInTheDocument();
});

test.each([
  ["Buy credits", "checkout", 502, "The payment page could not be reached. Try again in a moment."],
  ["Buy credits", "checkout", 404, "Nothing is sold on this server."],
  ["Manage payments", "portal", 404, "You have not bought anything yet."],
])("%s refused by %s with %i says why", async (button, path, status, said) => {
  server.use(
    http.post(api(`/billing/${path}`), () => HttpResponse.json({ error: "no" }, { status })),
  );
  const user = show();
  await user.click(await screen.findByRole("button", { name: button }));
  expect(await screen.findByRole("alert")).toHaveTextContent(said);
  expect(assign).not.toHaveBeenCalled();
});

test.each([
  ["you have the plan already", "You already have the plan."],
  [
    "you have a subscription already: change it on the billing portal",
    "You already have a subscription. Change it with Manage payments.",
  ],
  ["a reason this app does not know", "a reason this app does not know"],
])("a checkout refused because %s says so", async (error, said) => {
  server.use(
    http.post(api("/billing/checkout"), () => HttpResponse.json({ error }, { status: 409 })),
  );
  const user = show();
  await user.click(await screen.findByRole("button", { name: "Get the plan" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(said);
});

test("writes sizes as the reader does", () => {
  expect(size(1.5 * 1024 * MB, "en")).toBe("1.5 GB");
  expect(size(1.5 * 1024 * MB, "fr")).toMatch(/^1,5\sGo$/);
});

test("tells a full storage from another refusal of a file", () => {
  const full = new ApiError("your storage is full", 413, null);
  expect(refused("a.png", full)).toBe("a.png was not attached: your storage is full.");
  const big = new ApiError("attachments are limited to 25 MB", 413, null);
  expect(refused("a.png", big)).toBe("a.png was not attached: attachments are limited to 25 MB");
});

test("offers Individual or Team where team plans are sold", async () => {
  show({}, true);

  expect(await screen.findByRole("listitem", { name: "Individual" })).toHaveTextContent("€9");
  expect(screen.getByRole("listitem", { name: "Team" })).toHaveTextContent("per seat a month");
  expect(screen.getByRole("button", { name: "Choose Team" })).toBeEnabled();
});

test("says nothing of teams where they are not sold", async () => {
  show();

  expect(await screen.findByRole("button", { name: "Get the plan" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Choose Team" })).not.toBeInTheDocument();
});
