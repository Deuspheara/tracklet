import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { InWorkspace, testClient } from "@/test/render";
import { GithubAppSection } from "./github-app-section";

const connection = {
  id: "c1",
  account: "acme",
  created_at: 0,
  revoked: false,
  health: "healthy",
  synced_at: Date.now() - 120_000,
  next_sync_at: Date.now() + 7_200_000,
  changed_at: null,
  problem: null,
  repositories: ["acme/app"],
};
const app = {
  configured: true,
  background: true,
  delayed_since: null,
  connections: [connection],
  teams: [],
};

/** Answer the settings with `status` and remember what was asked. */
function server(status: unknown) {
  const asked: string[] = [];
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    asked.push(`${init?.method} ${new URL(url).pathname}`);
    const body = init?.method === "GET" ? status : { done: true };
    return new Response(JSON.stringify(body), { status: 200 });
  });
  return asked;
}

const show = () =>
  render(
    <InWorkspace client={testClient()}>
      <GithubAppSection />
    </InWorkspace>,
  );

describe("GithubAppSection", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("shows a connection and asks for a sync", async () => {
    const asked = server(app);
    show();
    expect(await screen.findByText("Receiving deliveries")).toBeVisible();
    expect(screen.getByText(/1 repository · read 2min ago · next in 2h/)).toBeVisible();
    expect(screen.getByRole("button", { name: "Connect another account" })).toBeEnabled();
    await userEvent.click(screen.getByRole("button", { name: "Sync now" }));
    await vi.waitFor(() =>
      expect(asked.some((a) => /^POST .*\/integrations\/github\/c1\/sync$/.test(a))).toBe(true),
    );
  });

  it("lists the repositories it reads", async () => {
    server(app);
    show();
    const toggle = await screen.findByRole("button", { name: "Repositories" });
    expect(screen.queryByRole("link", { name: "acme/app" })).toBeNull();
    await userEvent.click(toggle);
    expect(screen.getByRole("link", { name: "acme/app" })).toHaveAttribute(
      "href",
      "https://github.com/acme/app",
    );
  });

  it("offers to connect again what lost its access", async () => {
    const asked = server({ ...app, connections: [{ ...connection, revoked: true }] });
    show();
    await userEvent.click(await screen.findByRole("button", { name: "Connect again" }));
    await vi.waitFor(() =>
      expect(asked.some((a) => /^POST .*\/integrations\/github\/connect$/.test(a))).toBe(true),
    );
  });

  it("says what stops the sync", async () => {
    server({
      ...app,
      background: false,
      delayed_since: Date.now() - 600_000,
      connections: [{ ...connection, revoked: true }],
    });
    show();
    expect(await screen.findByText("Access removed")).toBeVisible();
    expect(screen.getByText(/runs no background work/)).toBeVisible();
    expect(screen.getByRole("status")).toHaveTextContent("delayed since 10min ago");
    expect(screen.queryByRole("button", { name: "Sync now" })).toBeNull();
  });

  it("stays out of the way on a server without the app", async () => {
    const asked = server({ ...app, configured: false, connections: [] });
    const { container } = show();
    await vi.waitFor(() => expect(asked).toHaveLength(1));
    expect(container).toBeEmptyDOMElement();
  });
});
