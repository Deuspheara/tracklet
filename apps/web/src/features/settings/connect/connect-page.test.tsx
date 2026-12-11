import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { InWorkspace, testClient } from "@/test/render";
import { AgentNames } from "./agent-names";
import { ConnectPage } from "./connect-page";

// The page's frame needs the app's shell; only what is inside it is tested here.
vi.mock("../settings-page", () => ({
  SettingsPage: ({ children }: { children: React.ReactNode }) => <>{children}</>,
}));

const key = (name: string) => ({
  id: `t-${name}`,
  name,
  kind: "agent",
  scopes: "read write comment",
  account_id: "a1",
  owner: name,
  agent_id: "a1",
  agent_name: name,
  created_at: 0,
  last_used_at: null,
});

/** The server: the key list holds `keys`; writes answer what they were sent. Keeps the writes. */
function server(keys: string[]) {
  const sent: [string, string, Record<string, unknown>][] = [];
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    const path = new URL(url).pathname.replace("/api/web/core", "");
    const method = init?.method ?? "GET";
    if (method === "GET") {
      return Response.json(path.endsWith("/tokens") ? { tokens: keys.map(key) } : {});
    }
    const body = JSON.parse(String(init?.body ?? "{}"));
    sent.push([method, path, body]);
    if (path.endsWith("/agents"))
      return Response.json({ agent_id: "new", name: body.name, token: "agt_new" });
    return Response.json({ agent_id: path.split("/").pop(), name: body.name });
  });
  return sent;
}

const inside = (node: React.ReactNode) =>
  render(<InWorkspace client={testClient()}>{node}</InWorkspace>);

describe("naming agents on the Connect page", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("suggests a free name, sends the one typed and refuses a blank one", async () => {
    const sent = server(["Claude Code"]);
    inside(<ConnectPage />);
    const field = screen.getByLabelText("Agent name");
    await waitFor(() => expect(field).toHaveValue("Claude Code 2"));

    await userEvent.clear(field);
    expect(screen.getByText("Give it a name.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Create key" })).toBeDisabled();

    await userEvent.type(field, "  HomeControl App ");
    await userEvent.click(screen.getByRole("button", { name: "Create key" }));
    await screen.findByText("Key created");
    expect(sent).toEqual([
      [
        "POST",
        expect.stringMatching(/\/agents$/),
        expect.objectContaining({ name: "HomeControl App" }),
      ],
    ]);
    // The next suggestion skips the name just given.
    await userEvent.selectOptions(screen.getByLabelText("Tool"), "codex");
    expect(screen.getByLabelText("Agent name")).toHaveValue("Codex");
  });

  it("asks no name for a key that acts as me", async () => {
    server([]);
    inside(<ConnectPage />);
    await userEvent.selectOptions(screen.getByLabelText("Acts as"), "me");
    expect(screen.queryByLabelText("Agent name")).toBeNull();
  });

  it("renames an agent", async () => {
    const sent = server([]);
    const bot = {
      id: "bot1",
      name: "Coding agent",
      email: "",
      color: "#555",
      is_agent: true,
      blocked: false,
      role: 1,
      avatar: { character: "robot", face: "visor", color: "#555" },
    };
    const gone = { ...bot, id: "bot2", name: "Old bot", role: null };
    inside(<AgentNames ws="ws1" agents={[bot, gone]} />);
    expect(screen.queryByText("Old bot")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Rename" }));
    const field = screen.getByLabelText("New name for Coding agent");
    await userEvent.clear(field);
    expect(screen.getByRole("button", { name: "Save" })).toBeDisabled();
    await userEvent.type(field, "Home Control{Enter}");
    await waitFor(() =>
      expect(sent).toEqual([["PATCH", "/workspaces/ws1/agents/bot1", { name: "Home Control" }]]),
    );
    await waitFor(() => expect(screen.queryByLabelText(/New name for/)).toBeNull());
  });
});
