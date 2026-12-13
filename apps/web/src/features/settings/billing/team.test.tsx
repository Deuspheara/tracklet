import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import { afterEach, expect, test, vi } from "vitest";
import type { TeamBillingStatus } from "@/api/generated";
import { WorkspaceProvider } from "@/features/workspace/context";
import { directory, ids } from "@/test/fixtures";
import { testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { AccountBillingPage } from "./account-billing-page";

vi.mock("@/features/shell/page-header", () => ({ PageHeader: () => null }));

const assign = vi.fn();
const billing = {
  enabled: true,
  sells: true,
  sells_outside_eu: false,
  plan_taxed: false,
  plan: false,
  seat: false,
  seat_workspace_id: null as string | null,
  credits_left: 0,
  monthly_credits: 0,
  storage_used_bytes: 0,
  storage_limit_bytes: 1024,
};
const none: TeamBillingStatus = {
  sells: true,
  running: false,
  seats: 0,
  paid_seats: 0,
  payment_failed: false,
  holders: [],
};
// 13 January 2027.
const running: TeamBillingStatus = {
  sells: true,
  running: true,
  seats: 2,
  paid_seats: 2,
  payment_failed: false,
  paid_until: 1_799_841_600,
  holders: [ids.me],
};

const ada = directory.users[0] as (typeof directory.users)[number];

const person = (id: string, name: string, more: object = {}) => ({
  ...ada,
  id,
  name,
  email: `${name.toLowerCase()}@acme.test`,
  role: 1,
  ...more,
});
const people = {
  ...directory,
  users: [
    ada,
    person("u2", "Grace"),
    person("u3", "Linus"),
    person("u4", "Bot", { is_agent: true }),
  ],
};

/** What the server was asked to change, as "METHOD path body". */
let asked: string[] = [];

function show(
  team: TeamBillingStatus,
  answer: Partial<typeof billing> = {},
  from?: "paid" | "added" | "portal",
) {
  vi.stubGlobal("location", { ...window.location, assign });
  const note = async (request: Request) => {
    const body = await request.text();
    const path = new URL(request.url).pathname.split(`/billing/team/${ids.ws}`)[1];
    asked.push(`${request.method} ${path} ${body}`.trim());
  };
  server.use(
    http.get(api("/billing"), () => HttpResponse.json({ ...billing, ...answer })),
    http.get(api(`/billing/team/${ids.ws}`), () => HttpResponse.json(team)),
    http.post(api(`/billing/team/${ids.ws}/checkout`), async ({ request }) => {
      await note(request);
      return HttpResponse.json({ url: "https://pay.test/team" });
    }),
    http.post(api(`/billing/team/${ids.ws}/portal`), () =>
      HttpResponse.json({ url: "https://pay.test/portal" }),
    ),
    http.all(api(`/billing/team/${ids.ws}/seats/:account`), async ({ request }) => {
      await note(request);
      return new HttpResponse(null, { status: 200 });
    }),
  );
  const workspace = { id: ids.ws, slug: "acme", name: "Acme" };
  const session = {
    account: { id: ids.me, email: "ada@acme.test", name: "Ada" },
    workspaces: [workspace, { id: "ws-zeta", slug: "zeta", name: "Zeta" }],
  };
  render(
    <QueryClientProvider client={testClient()}>
      <WorkspaceProvider current={workspace} directory={people} session={session}>
        <AccountBillingPage from={from} />
      </WorkspaceProvider>
    </QueryClientProvider>,
  );
  return userEvent.setup();
}

afterEach(() => {
  vi.unstubAllGlobals();
  assign.mockReset();
  asked = [];
});

test("buys a chosen number of seats and says what they cost", async () => {
  const user = show(none);
  await user.click(await screen.findByRole("button", { name: "Choose Team" }));
  const form = screen.getByRole("form", { name: "Buy seats" });
  const seats = within(form).getByRole("spinbutton", { name: "Number of seats" });
  // One for each person to start from: the agent needs none.
  expect(seats).toHaveValue(3);
  expect(form).toHaveTextContent("3 seats × €9");
  expect(form).toHaveTextContent("€27 a month");

  await user.clear(seats);
  expect(within(form).getByRole("button", { name: "Continue to payment" })).toBeDisabled();
  await user.type(seats, "5");
  expect(form).toHaveTextContent("€45 a month");
  expect(form).not.toHaveTextContent(/tax|VAT/i);
  await user.click(within(form).getByRole("button", { name: "Continue to payment" }));

  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/team"));
  expect(asked).toEqual(['POST /checkout {"seats":5}']);
});

test("gives and takes seats, but never more than were bought", async () => {
  const user = show({ ...running, seats: 1 });
  const mine = await screen.findByRole("switch", { name: "Seat for Ada" });
  expect(mine).toBeChecked();
  expect(screen.getByRole("switch", { name: "Seat for Grace" })).toHaveAttribute(
    "aria-disabled",
    "true",
  );
  expect(screen.queryByRole("switch", { name: "Seat for Bot" })).not.toBeInTheDocument();
  await user.click(mine);
  await vi.waitFor(() => expect(asked).toEqual([`DELETE /seats/${ids.me}`]));
});

test("gives a free seat", async () => {
  const user = show(running);
  await user.click(await screen.findByRole("switch", { name: "Seat for Grace" }));
  await vi.waitFor(() => expect(asked).toEqual(["PUT /seats/u2"]));
});

test("asks before changing the number of seats, and links to a payment to confirm", async () => {
  server.use(
    http.put(api(`/billing/team/${ids.ws}/seats`), async ({ request }) => {
      asked.push(`PUT /seats ${await request.text()}`);
      return HttpResponse.json({ pay_url: "https://pay.test/confirm" });
    }),
  );
  const user = show(running);
  const seats = await screen.findByRole("spinbutton", { name: "Number of seats" });
  expect(screen.getByRole("button", { name: "Change" })).toBeDisabled();
  await user.clear(seats);
  await user.type(seats, "4");
  await user.click(screen.getByRole("button", { name: "Change" }));
  const dialog = await screen.findByRole("dialog");
  expect(dialog).toHaveTextContent("Change to 4 seats?");
  expect(dialog).toHaveTextContent("€36 a month");
  expect(asked).toEqual([]);
  await user.click(within(dialog).getByRole("button", { name: "Change" }));

  expect(await screen.findByRole("link", { name: "Confirm the payment" })).toHaveAttribute(
    "href",
    "https://pay.test/confirm",
  );
  // The number stays as it was until the bank's confirmation is in.
  expect(seats).toHaveValue(2);
  expect(asked).toEqual(['PUT /seats {"seats":4}']);
});

test("does not go below the seats given", async () => {
  const user = show({ ...running, seats: 3, holders: [ids.me, "u2"] });
  const seats = await screen.findByRole("spinbutton", { name: "Number of seats" });
  await user.clear(seats);
  await user.type(seats, "1");
  expect(screen.getByText(/2 seats are given/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Change" })).toBeDisabled();
});

test("says why the number of seats was not changed", async () => {
  server.use(
    http.put(api(`/billing/team/${ids.ws}/seats`), () =>
      HttpResponse.json({ error: "the payment for more seats was declined" }, { status: 409 }),
    ),
  );
  const user = show(running);
  const seats = await screen.findByRole("spinbutton", { name: "Number of seats" });
  await user.clear(seats);
  await user.type(seats, "3");
  await user.click(screen.getByRole("button", { name: "Change" }));
  await user.click(
    within(await screen.findByRole("dialog")).getByRole("button", { name: "Change" }),
  );
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "Your card was declined and nothing changed.",
  );
});

test("opens the team's invoices on the provider's page", async () => {
  const user = show(running);
  await user.click(await screen.findByRole("button", { name: "Invoices and card" }));
  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/portal"));
});

test("tells a seated person they have nothing to pay", async () => {
  show({ ...none, sells: false }, { plan: true, seat: true });
  expect(await screen.findByText("Your workspace gives you a seat")).toBeInTheDocument();
  expect(screen.getByText(/you can cancel it with Manage payments/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Get the plan" })).not.toBeInTheDocument();
});

test("offers an admin seated elsewhere the team plan, not a plan of their own", async () => {
  show({ ...none, sells: true }, { plan: true, seat: true });
  expect(await screen.findByRole("button", { name: "Choose Team" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Get the plan" })).not.toBeInTheDocument();
});

test("says it is updating to someone coming back from a payment", async () => {
  show(none, {}, "paid");
  expect(await screen.findByText(/Updating your plan/)).toBeInTheDocument();
});

test("goes back to the seats already paid for before going past them", async () => {
  const user = show({ ...running, paid_seats: 4 });
  const seats = await screen.findByRole("spinbutton", { name: "Number of seats" });
  expect(screen.getByText(/4 seats are paid for this period/)).toBeInTheDocument();
  await user.clear(seats);
  await user.type(seats, "5");
  expect(screen.getByRole("button", { name: "Change" })).toBeDisabled();
  await user.clear(seats);
  await user.type(seats, "4");
  await user.click(screen.getByRole("button", { name: "Change" }));
  expect(await screen.findByRole("dialog")).toHaveTextContent("Nothing is charged now");
});

test("says when new seats are not paid for yet", async () => {
  show({ ...running, seats: 3 });
  expect(await screen.findByText(/not confirmed yet/)).toBeInTheDocument();
});

test("stops saying it is updating once the plan just bought is in", async () => {
  show(none, { plan: true }, "paid");
  expect(await screen.findByText("Thank you. Your plan is on.")).toBeInTheDocument();
  expect(screen.queryByText(/Updating your plan/)).not.toBeInTheDocument();
});

test("does not thank a subscriber for a plan when they bought something else", async () => {
  show(none, { plan: true }, "added");
  expect(await screen.findByText(/Updating your plan/)).toBeInTheDocument();
  await screen.findByRole("button", { name: "Buy credits" });
  expect(screen.queryByText("Thank you. Your plan is on.")).not.toBeInTheDocument();
});

test("names the workspace whose seat it is, not the one on screen", async () => {
  show({ ...none, sells: false }, { seat: true, seat_workspace_id: "ws-zeta" });
  expect(await screen.findByText("Zeta")).toBeInTheDocument();
  expect(screen.queryByText("Acme")).not.toBeInTheDocument();
  expect(screen.getByText("Zeta gives you a seat")).toBeInTheDocument();
  expect(screen.queryByText("Your workspace gives you a seat")).not.toBeInTheDocument();
});

test("says a team payment failed and leads to the portal instead of selling again", async () => {
  const user = show({ ...none, payment_failed: true });
  expect(await screen.findByText("The team plan’s last payment failed.")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Choose Team" })).not.toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Manage team payments" }));
  await vi.waitFor(() => expect(assign).toHaveBeenCalledWith("https://pay.test/portal"));
});

test("does not say the seats stopped while a failed payment is still being retried", async () => {
  show({ ...running, payment_failed: true });
  expect(await screen.findByText("The team plan’s last payment failed.")).toBeInTheDocument();
  expect(screen.getByText(/Your seats stay on for now/)).toBeInTheDocument();
  expect(screen.queryByText(/No seat counts/)).not.toBeInTheDocument();
});

test("asks about the team again when the reader comes back from the payment's tab", async () => {
  show(running);
  await screen.findByRole("spinbutton", { name: "Number of seats" });
  server.use(
    http.get(api(`/billing/team/${ids.ws}`), () =>
      HttpResponse.json({ ...running, seats: 3, paid_seats: 3 }),
    ),
  );
  // What a browser sends when its tab is shown again.
  window.dispatchEvent(new Event("visibilitychange"));
  await vi.waitFor(() =>
    expect(screen.getByRole("spinbutton", { name: "Number of seats" })).toHaveValue(3),
  );
});
