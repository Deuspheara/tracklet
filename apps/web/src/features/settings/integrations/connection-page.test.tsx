import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { InWorkspace, testClient } from "@/test/render";
import { ConnectionPage } from "./connection-page";
import { ConnectionsPage } from "./connections-page";

vi.mock("@tanstack/react-router", () => ({
  Link: ({
    children,
    to,
    params,
    className,
  }: {
    children: ReactNode;
    to: string;
    params?: Record<string, string>;
    className?: string;
  }) => (
    <a
      className={className}
      href={to.replace("$slug", "acme").replace("$provider", params?.provider ?? "")}
    >
      {children}
    </a>
  ),
}));
vi.mock("@/features/shell/page-header", () => ({ PageHeader: () => null }));

/** The stand-in, as the server describes it: no screen code knows it. */
const standin = {
  id: "standin",
  name: "Stand-in",
  summary: "A connector with no outside service, to try connections with.",
  sign_in: "none",
  abilities: ["connect", "sync"],
  events: [],
  resources: { one: "resource", many: "resources", url: null, per_team: true },
  settings: ["CONNECTOR_STAND_IN"],
  link_hosts: [],
  page: null,
  webhook_path: null,
};
const github = {
  ...standin,
  id: "github",
  name: "GitHub",
  summary: "Pull requests link to issues.",
  abilities: [],
  resources: {
    one: "repository",
    many: "repositories",
    url: "https://github.com/{}",
    per_team: true,
  },
  settings: ["GITHUB_APP_ID"],
  page: "github",
};
const status = {
  configured: true,
  background: true,
  delayed_since: null,
  connections: [
    {
      id: "c1",
      account: "Stand-in account",
      created_at: 0,
      revoked: false,
      health: "unproven",
      synced_at: Date.now() - 60_000,
      next_sync_at: null,
      changed_at: null,
      problem: null,
      repositories: ["alpha", "beta"],
    },
  ],
  teams: [],
  connector: standin,
  choices: [
    { id: "t1", name: "Eng", key: "ENG", resources: null },
    { id: "t2", name: "Ops", key: "OPS", resources: ["alpha"] },
  ],
  resources: ["alpha", "beta"],
};

/** Answer GETs with `answer` and remember every request. */
function server(answer: unknown) {
  const asked: { what: string; body?: unknown }[] = [];
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    const what = `${init?.method} ${new URL(url).pathname}`;
    asked.push({ what, body: init?.body ? JSON.parse(String(init.body)) : undefined });
    const got = what.endsWith("/webhooks")
      ? { configured: true, webhooks: [] }
      : what.includes("connected-apps")
        ? []
        : answer;
    const body = init?.method === "GET" ? got : { url: "https://x.test/" };
    return new Response(JSON.stringify(body), { status: 200 });
  });
  return asked;
}

const inWorkspace = (children: ReactNode, role?: number) =>
  render(
    <InWorkspace client={testClient()} role={role}>
      {children}
    </InWorkspace>,
  );

describe("ConnectionsPage", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("offers every connector the server describes, and never the test one", async () => {
    server({
      background: true,
      connectors: [
        { connector: github, configured: false, connections: 0, revoked: 0 },
        {
          connector: { ...standin, id: "other", name: "Other" },
          configured: true,
          connections: 1,
          revoked: 0,
        },
        { connector: standin, configured: true, connections: 1, revoked: 0 },
      ],
    });
    inWorkspace(<ConnectionsPage />);
    const manage = await screen.findByRole("link", { name: "Manage Other" });
    expect(manage).toHaveAttribute("href", "/acme/settings/connections/other");
    expect(screen.queryByRole("link", { name: /Stand-in/ })).toBeNull();
    expect(screen.getByRole("link", { name: "Connect GitHub" })).toBeVisible();
  });

  it("says when an account needs connecting again", async () => {
    server({
      background: true,
      connectors: [{ connector: github, configured: true, connections: 1, revoked: 1 }],
    });
    inWorkspace(<ConnectionsPage />);
    expect(await screen.findByText("Reconnect needed")).toBeVisible();
    expect(screen.getByRole("link", { name: "Manage GitHub" })).toBeVisible();
  });

  it("gives a member the agents and none of the tools an admin sets up", async () => {
    const asked = server({ background: true, connectors: [] });
    inWorkspace(<ConnectionsPage />, 1);
    expect(screen.getByRole("link", { name: /Your agents/ })).toBeVisible();
    expect(screen.queryByRole("link", { name: /Webhooks/ })).toBeNull();
    expect(asked.some((a) => a.what.endsWith("/webhooks"))).toBe(false);
  });
});

describe("ConnectionPage", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("draws a connector it has never seen from its description", async () => {
    const asked = server(status);
    inWorkspace(<ConnectionPage provider="standin" />);
    expect(await screen.findByText("Stand-in account")).toBeVisible();
    expect(screen.getByText(/2 resources · read 1min ago/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: "Resources" }));
    expect(screen.getByRole("list", { name: "Resources of Stand-in account" })).toHaveTextContent(
      "alphabeta",
    );
    await userEvent.click(screen.getByRole("button", { name: "Sync now" }));
    await vi.waitFor(() =>
      expect(asked.some((a) => a.what.endsWith("/integrations/standin/c1/sync"))).toBe(true),
    );
    await userEvent.click(screen.getByRole("button", { name: "Connect another account" }));
    await vi.waitFor(() =>
      expect(asked.some((a) => a.what.endsWith("/integrations/standin/connect"))).toBe(true),
    );
  });

  it("shows admins what a connection skipped, and why", async () => {
    const at = Date.now() - 5 * 60_000;
    const [first] = status.connections;
    server({
      ...status,
      connections: [
        {
          ...first,
          skipped: [
            {
              what: 'alert "High error rate" on project api',
              problem: "team ENG doesn't take project api",
              at,
            },
            { what: 'alert "Errors" on project web', problem: "no team TRX", at: at - 60_000 },
          ],
        },
      ],
    });
    inWorkspace(<ConnectionPage provider="standin" />);
    const toggle = await screen.findByRole("button", { name: "2 skipped" });
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("no team TRX")).toBeNull();
    await userEvent.click(toggle);
    const list = screen.getByRole("list", { name: "Skipped by Stand-in account" });
    const items = list.querySelectorAll("li");
    expect(items).toHaveLength(2);
    expect(items[0]).toHaveTextContent(
      'alert "High error rate" on project api · 5min agoteam ENG doesn\'t take project api',
    );
    expect(items[1]).toHaveTextContent("no team TRX");
  });

  it("shows nothing skipped when a connection skipped nothing", async () => {
    server(status);
    inWorkspace(<ConnectionPage provider="standin" />);
    await screen.findByText("Stand-in account");
    expect(screen.queryByRole("button", { name: /skipped/ })).toBeNull();
  });

  it("lets each team choose its resources", async () => {
    const asked = server(status);
    inWorkspace(<ConnectionPage provider="standin" />);
    const all = await screen.findByRole("switch", { name: "All resources for Eng" });
    expect(all).toBeChecked();
    await userEvent.click(all);
    await vi.waitFor(() => {
      const put = asked.find((a) => a.what.endsWith("/integrations/standin/teams/t1/resources"));
      expect(put?.body).toEqual({ resources: [] });
    });
    const ops = screen.getByRole("group", { name: "Ops resources" });
    const boxes = ops.querySelectorAll("input");
    expect([...boxes].map((b) => b.checked)).toEqual([true, false]);
    await userEvent.click(boxes[1] as HTMLInputElement);
    await vi.waitFor(() => {
      const put = asked.find((a) => a.what.endsWith("/teams/t2/resources"));
      expect(put?.body).toEqual({ resources: ["alpha", "beta"] });
    });
  });

  it("offers Slack's channels by name, none until a team chooses", async () => {
    const slack = {
      ...standin,
      id: "slack",
      name: "Slack",
      resources: {
        one: "channel",
        many: "channels",
        url: null,
        per_team: true,
        default_all: false,
      },
    };
    const asked = server({
      ...status,
      connector: slack,
      choices: [{ id: "t1", name: "Eng", key: "ENG", resources: null }],
      resources: ["C0ENG", "C0OPS"],
      labels: { C0ENG: "eng", C0OPS: "ops" },
    });
    inWorkspace(<ConnectionPage provider="slack" />);
    const eng = await screen.findByRole("group", { name: "Eng channels" });
    expect(screen.queryByRole("switch", { name: "All channels for Eng" })).toBeNull();
    expect(eng).toHaveTextContent("#eng#ops");
    expect(screen.getByText(/takes none unless you choose/)).toBeVisible();
    expect(screen.getByText(/Everyone in a chosen channel reads/)).toBeVisible();
    await userEvent.click(eng.querySelectorAll("input")[0] as HTMLInputElement);
    await vi.waitFor(() => {
      const put = asked.find((a) => a.what.endsWith("/integrations/slack/teams/t1/resources"));
      expect(put?.body).toEqual({ resources: ["C0ENG"] });
    });
  });

  it("points GitHub to its own page", async () => {
    server({ ...status, configured: false, connector: github, connections: [] });
    inWorkspace(<ConnectionPage provider="github" />);
    expect(await screen.findByRole("link", { name: "its own page" })).toHaveAttribute(
      "href",
      "/acme/settings/github",
    );
    expect(screen.getByText(/not set up for GitHub \(it needs GITHUB_APP_ID\)/)).toBeVisible();
    expect(screen.queryByRole("button", { name: /Connect/ })).toBeNull();
  });
});
