import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { HttpResponse, http } from "msw";
import { expect, test, vi } from "vitest";
import { testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { ConsentPage } from "./consent-page";

const asked = {
  client_name: "Helper",
  domain: null,
  document_host: null,
  verified: false,
  kind: "assistant",
  scopes: ["read", "write", "comment"],
  workspaces: [
    { id: "w1", slug: "acme", name: "Acme" },
    { id: "w2", slug: "beta", name: "Beta" },
  ],
};

function show() {
  const go = vi.fn();
  render(
    <QueryClientProvider client={testClient()}>
      <ConsentPage request="req1" go={go} />
    </QueryClientProvider>,
  );
  return { go, user: userEvent.setup() };
}

test("says who asks and what for, and connects the chosen workspace", async () => {
  let body: unknown;
  server.use(
    http.get(api("/oauth/requests/req1"), () => HttpResponse.json(asked)),
    http.post(api("/oauth/requests/req1/approve"), async ({ request }) => {
      body = await request.json();
      return HttpResponse.json({ redirect_to: "http://127.0.0.1/cb?code=c" });
    }),
  );
  const { go, user } = show();
  expect(await screen.findByRole("heading", { name: "Connect Helper" })).toBeTruthy();
  expect(screen.getByText("an app on this device")).toBeTruthy();
  expect(screen.getByText(/Nothing vouches for this app/)).toBeTruthy();
  expect(screen.getByText(/agent rules/)).toBeTruthy();
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
  await user.selectOptions(screen.getByLabelText("Workspace"), "w2");
  await user.click(screen.getByRole("button", { name: "Connect" }));
  await vi.waitFor(() => expect(go).toHaveBeenCalledWith("http://127.0.0.1/cb?code=c"));
  expect(body).toEqual({ workspace_id: "w2" });
});

test("cancelling sends the refusal back, and an expired request says so", async () => {
  server.use(
    http.get(api("/oauth/requests/req1"), () => HttpResponse.json({ ...asked, verified: true })),
    http.post(api("/oauth/requests/req1/deny"), () =>
      HttpResponse.json({ redirect_to: "https://app.example/cb?error=access_denied" }),
    ),
  );
  const { go, user } = show();
  await user.click(await screen.findByRole("button", { name: "Cancel" }));
  await vi.waitFor(() =>
    expect(go).toHaveBeenCalledWith("https://app.example/cb?error=access_denied"),
  );
  expect(screen.queryByText(/Nothing vouches/)).toBeNull();
});

test("an expired request says so", async () => {
  server.use(
    http.get(api("/oauth/requests/req1"), () =>
      HttpResponse.json(
        { error: "this request has expired: start again from the app" },
        { status: 404 },
      ),
    ),
  );
  show();
  expect(await screen.findByText(/start again from the app/)).toBeTruthy();
});
