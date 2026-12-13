import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { MemberCard } from "./member-card";
import { NoCreditsLeft, PlanInvitation } from "./offer";

// A link needs a router, which these pieces do not otherwise use.
vi.mock("@tanstack/react-router", () => ({
  Link: ({ children }: { children: ReactNode }) => <a href="/billing">{children}</a>,
}));

const free = {
  enabled: true,
  sells: true,
  sells_outside_eu: false,
  plan_taxed: false,
  plan: false,
  seat: false,
  credits_left: 0,
  monthly_credits: 0,
  storage_used_bytes: 0,
  storage_limit_bytes: 1024,
};

function show(answer: Partial<typeof free> = {}) {
  server.use(http.get(api("/billing"), () => HttpResponse.json({ ...free, ...answer })));
  const client = testClient();
  const view = render(
    <InWorkspace client={client}>
      <PlanInvitation place="corner" />
      <NoCreditsLeft />
    </InWorkspace>,
  );
  const answered = () =>
    expect.poll(() => client.isFetching() === 0 && client.getQueryCache().getAll().length > 0);
  return { ...view, answered };
}

afterEach(() => localStorage.clear());

test("invites a free account, and stays closed once closed", async () => {
  const user = userEvent.setup();
  const first = show();
  await user.click(await screen.findByRole("button", { name: "Hide for 30 days" }));
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
  first.unmount();

  await show().answered().toBe(true);
  await screen.findByText(/no AI credits left/);
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
});

test("comes back after 30 days", async () => {
  const keys: string[] = [];
  const user = userEvent.setup();
  const first = show();
  await user.click(await screen.findByRole("button", { name: "Hide for 30 days" }));
  for (let i = 0; i < localStorage.length; i++) keys.push(localStorage.key(i) as string);
  first.unmount();
  for (const key of keys) localStorage.setItem(key, String(Date.now() - 31 * 86_400_000));

  show();
  expect(await screen.findByRole("complementary")).toBeInTheDocument();
});

test.each([
  ["a subscriber", { plan: true }],
  ["someone with a seat", { seat: true }],
  ["a server that sells nothing", { sells: false }],
  ["a server without payments", { enabled: false }],
])("never invites %s", async (_, answer) => {
  await show(answer).answered().toBe(true);
  expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
});

test("offers a subscriber out of credits more of them, not the plan", async () => {
  show({ plan: true });
  expect(await screen.findByRole("link", { name: "Buy credits" })).toBeInTheDocument();
});

test("says credits are out, with no way to buy, where nothing is sold", async () => {
  await show({ plan: true, sells: false }).answered().toBe(true);
  expect(await screen.findByText(/no AI credits left/)).toBeInTheDocument();
  expect(screen.queryByRole("link")).not.toBeInTheDocument();
});

test("says nothing of credits while some are left", async () => {
  await show({ credits_left: 3 }).answered().toBe(true);
  expect(screen.queryByText(/no AI credits left/)).not.toBeInTheDocument();
});

test("writes on the card only what the server says", () => {
  const { rerender } = render(<MemberCard name="Ada" workspace="Acme" seat={false} />);
  const card = screen.getByRole("figure");
  expect(card).toHaveTextContent("MemberAda");
  expect(card).toHaveTextContent("WorkspaceAll workspacesPlanIndividual");
  expect(screen.queryByText("Since")).not.toBeInTheDocument();

  rerender(<MemberCard name="Ada" workspace="Acme" seat since={Date.UTC(2027, 0, 5, 12) / 1000} />);
  expect(card).toHaveTextContent("WorkspaceAcmeSinceJan 5, 2027PlanTeam seat");
});
