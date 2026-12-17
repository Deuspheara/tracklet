import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ids } from "@/test/fixtures";
import { InWorkspace, testClient } from "@/test/render";
import { ApprovalCard } from "./approval-card";
import { Rules } from "./rules";
import { Runs } from "./runs";

const approval = {
  id: "a1",
  why: "limit",
  tool: "link_pr_to_issue",
  run_id: "r1",
  summary: "Link pull request acme/app#6 to ENG-6.",
  effect: "write" as const,
  rows: 1,
  requested_for: ids.me,
  requested_name: "Ada",
  created_at: 0,
  expires_at: Date.now() + 86_400_000 * 7,
  hidden: false,
};

/** Answer every write with `answer` and keep what was sent. */
function server(answer: unknown) {
  const sent: [string, unknown][] = [];
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    sent.push([new URL(url).pathname, init?.body ? JSON.parse(String(init.body)) : undefined]);
    return new Response(JSON.stringify(answer), { status: 200 });
  });
  return sent;
}

const inside = (node: React.ReactNode) =>
  render(<InWorkspace client={testClient()}>{node}</InWorkspace>);

describe("ApprovalCard", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("shows what would happen and sends the decision, with or without a batch", async () => {
    const sent = server({ decided: "taken" });
    inside(<ApprovalCard approval={approval} batch={50} />);
    expect(screen.getByText(approval.summary)).toBeVisible();
    expect(screen.getByText(/passes a write limit · expires in 7d/)).toBeVisible();
    await userEvent.click(screen.getByRole("button", { name: /up to 10 more/ }));
    await vi.waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]?.[0]).toBe(`/api/web/core/workspaces/${ids.ws}/ai/approvals/a1`);
    expect(sent[0]?.[1]).toEqual({ approve: true, batch: 10 });
    await userEvent.click(screen.getByRole("button", { name: "Reject" }));
    await vi.waitFor(() => expect(sent.at(-1)?.[1]).toEqual({ approve: false }));
  });

  it("offers no batch for what leaves Tracklet", () => {
    inside(<ApprovalCard approval={{ ...approval, effect: "external" }} batch={50} />);
    expect(screen.queryByRole("button", { name: /more like it/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Approve" })).toBeEnabled();
  });

  it("offers no more than the workspace lets a batch cover", () => {
    inside(<ApprovalCard approval={approval} batch={3} />);
    expect(screen.getByRole("button", { name: /up to 3 more/ })).toBeEnabled();
  });

  it("lets what cannot be read be refused, not approved", () => {
    inside(<ApprovalCard approval={{ ...approval, hidden: true }} batch={50} />);
    expect(screen.queryByRole("button", { name: /Approve/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Reject" })).toBeEnabled();
  });
});

describe("Runs", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("starts a run with what was typed", async () => {
    const sent = server({ id: "r2" });
    inside(<Runs runs={[]} unavailable={null} bounds="A run stops." />);
    expect(screen.getByRole("button", { name: "Start" })).toBeDisabled();
    expect(screen.getByText(/A run stops\./)).toBeVisible();
    await userEvent.type(screen.getByLabelText("What the agent should do"), "Link it");
    await userEvent.click(screen.getByRole("button", { name: "Start" }));
    await vi.waitFor(() => expect(sent[0]?.[1]).toEqual({ prompt: "Link it" }));
  });

  it("says why there are none", () => {
    inside(<Runs runs={[]} unavailable="this server has no model API key" bounds="" />);
    expect(screen.getByText(/no model API key/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Start" })).toBeNull();
  });
});

const settings = {
  enabled: true,
  confirm_writes: false,
  per_run: 5,
  per_hour: 20,
  batch: 50,
  pull_request_access: "github_teams" as const,
  link_without_approval: false,
  limits: [
    { key: "run_cost_cents", value: 50, own: 50, default: 200, min: 1, max: 200 },
    { key: "run_rows", value: 5, own: null, default: 5, min: 0, max: 5 },
  ],
};

describe("Rules", () => {
  afterEach(() => vi.unstubAllGlobals());
  const base = { enabled: true, confirm_writes: false };

  it("says under the switch whether agents act", () => {
    const off = "Off: every action is refused.";
    const on = "On: agents can act, within the limits below.";
    const view = inside(<Rules settings={settings} />);
    expect(screen.getByText(on)).toBeVisible();
    expect(screen.queryByText(off)).toBeNull();
    view.unmount();
    inside(<Rules settings={{ ...settings, enabled: false }} />);
    expect(screen.getByText(off)).toBeVisible();
    expect(screen.queryByText(on)).toBeNull();
  });

  it("saves who reaches pull requests, keeping the rest", async () => {
    const sent = server({ saved: true });
    inside(<Rules settings={settings} />);
    await userEvent.selectOptions(
      screen.getByRole("combobox", { name: "Pull requests through agents" }),
      "Admins only",
    );
    await vi.waitFor(() =>
      expect(sent[0]?.[1]).toEqual({ ...base, pull_request_access: "admins" }),
    );
  });

  it("lets pull requests be linked without approval, unless every change is approved", async () => {
    const sent = server({ saved: true });
    const view = inside(<Rules settings={settings} />);
    const name = { name: "Link pull requests without approval" };
    await userEvent.click(screen.getByRole("switch", name));
    await vi.waitFor(() => expect(sent[0]?.[1]).toEqual({ ...base, link_without_approval: true }));
    view.unmount();
    inside(<Rules settings={{ ...settings, confirm_writes: true }} />);
    expect(screen.getByRole("switch", name)).toHaveAttribute("aria-disabled", "true");
  });

  it("saves the trusted domains as a list", async () => {
    const sent = server({ saved: true });
    inside(<Rules settings={{ ...settings, allowed_domains: ["a.example"] }} />);
    const field = screen.getByRole("textbox", { name: "Trusted domains" });
    expect(field).toHaveValue("a.example");
    await userEvent.clear(field);
    await userEvent.type(field, "a.example, docs.b.example{Enter}");
    await vi.waitFor(() =>
      expect(sent[0]?.[1]).toEqual({
        ...base,
        allowed_domains: ["a.example", "docs.b.example"],
      }),
    );
  });

  it("saves a limit in the server's units and puts it back to the default", async () => {
    const sent = server({ saved: true });
    inside(<Rules settings={settings} />);
    const spend = screen.getByRole("textbox", { name: "Credits for a run" });
    expect(spend).toHaveValue("50");
    await userEvent.clear(spend);
    await userEvent.type(spend, "125{Enter}");
    await vi.waitFor(() =>
      expect(sent[0]?.[1]).toEqual({ ...base, limits: { run_cost_cents: 125 } }),
    );
    await userEvent.click(
      screen.getByRole("button", { name: "Credits for a run: back to the default" }),
    );
    await vi.waitFor(() =>
      expect(sent.at(-1)?.[1]).toEqual({ ...base, limits: { run_cost_cents: null } }),
    );
  });

  it("says what is allowed instead of sending what is not", async () => {
    const sent = server({ saved: true });
    inside(<Rules settings={settings} />);
    const rows = screen.getByRole("textbox", { name: "Changes in a run" });
    await userEvent.clear(rows);
    await userEvent.type(rows, "9{Enter}");
    expect(screen.getByRole("alert")).toHaveTextContent(
      "Changes in a run: from 0 to 5 on this server.",
    );
    expect(sent).toHaveLength(0);
  });
});
