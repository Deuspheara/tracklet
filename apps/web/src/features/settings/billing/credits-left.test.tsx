import { render, screen } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import { expect, test } from "vitest";
import { InWorkspace, testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { CreditsLeft, useCreditsRefresh } from "./credits-left";

const billed = {
  enabled: true,
  sells: true,
  sells_outside_eu: false,
  plan_taxed: false,
  plan: true,
  seat: false,
  credits_left: 1200,
  monthly_credits: 400,
  storage_used_bytes: 0,
  storage_limit_bytes: 1024,
};

function Shown({ turn }: { turn?: string }) {
  useCreditsRefresh(turn);
  return <CreditsLeft />;
}

test("says the credits left, and asks again once a turn has ended", async () => {
  let left = 1200;
  server.use(http.get(api("/billing"), () => HttpResponse.json({ ...billed, credits_left: left })));
  const client = testClient();
  const view = render(
    <InWorkspace client={client}>
      <Shown />
    </InWorkspace>,
  );
  expect(await screen.findByText("1,200 AI credits left")).toBeInTheDocument();

  left = 1;
  view.rerender(
    <InWorkspace client={client}>
      <Shown turn="t1:done" />
    </InWorkspace>,
  );
  expect(await screen.findByText("1 AI credit left")).toBeInTheDocument();
});

test("shows nothing where the server bills nothing", async () => {
  server.use(http.get(api("/billing"), () => HttpResponse.json({ ...billed, enabled: false })));
  const client = testClient();
  const { container } = render(
    <InWorkspace client={client}>
      <Shown />
    </InWorkspace>,
  );
  await expect
    .poll(() => client.isFetching() === 0 && client.getQueryCache().getAll().length > 0)
    .toBe(true);
  expect(container).toBeEmptyDOMElement();
});
