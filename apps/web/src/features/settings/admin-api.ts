/** Reading and changing invitations, tokens, agents, GitHub and webhooks. */
import { queryOptions, useMutation, useQueryClient } from "@tanstack/react-query";
import { z } from "zod";
import { core } from "@/api/core";
import { recap } from "@/features/agent/recap";
import { signature } from "@/features/agent/signed";

const anything = z.unknown();

export const invitation = z.object({
  id: z.string(),
  email: z.string(),
  role: z.number(),
  team_id: z.string().nullable(),
  created_at: z.number(),
  expires_at: z.number(),
  invited_by: z.string().nullable(),
});

export const token = z.object({
  id: z.string(),
  name: z.string(),
  kind: z.string(),
  scopes: z.string(),
  account_id: z.string(),
  owner: z.string(),
  /** The agent an agent key acts as, by its current name; null for a personal key. */
  agent_id: z.string().nullable().optional(),
  agent_name: z.string().nullable().optional(),
  created_at: z.number(),
  last_used_at: z.number().nullable(),
});

const rule = z.string().nullable();
/** A team and where GitHub moves its issues. */
export const githubTeam = z.object({
  id: z.string(),
  name: z.string(),
  key: z.string(),
  enabled: z.boolean(),
  on_start: rule,
  on_review: rule,
  on_merge: rule,
  states: z.array(z.object({ id: z.string(), name: z.string(), kind: z.number() })),
});

export const github = z.object({
  configured: z.boolean(),
  connected: z.boolean(),
  local_only: z.boolean(),
  webhook_url: z.string().nullable(),
  last_delivery_at: z.number().nullable().optional(),
  last_delivery: z.string().nullable().optional(),
  rejected_at: z.number().nullable().optional(),
  teams: z.array(githubTeam),
});

/** The connections made through the server's GitHub App. */
export const githubApp = z.object({
  /** The server has a GitHub App's settings. */
  configured: z.boolean(),
  /** The server runs background work, so connections sync. */
  background: z.boolean(),
  /** Since when work has been waiting to start. */
  delayed_since: z.number().nullable(),
  connections: z.array(
    z.object({
      id: z.string(),
      account: z.string(),
      created_at: z.number(),
      revoked: z.boolean(),
      health: z.enum(["healthy", "unproven", "failing"]),
      synced_at: z.number().nullable(),
      next_sync_at: z.number().nullable(),
      changed_at: z.number().nullable(),
      problem: z.string().nullable(),
      repositories: z.array(z.string()),
      /** What it received but could not apply (an alert that reached no team…), newest first;
       * the latest few only. */
      skipped: z
        .array(z.object({ what: z.string(), problem: z.string(), at: z.number() }))
        .default([]),
    }),
  ),
  teams: z.array(githubTeam),
});

/** What a connector is, as the server describes it (ADR 0030): screens are drawn from it. */
export const connectorDescription = z.object({
  id: z.string(),
  name: z.string(),
  summary: z.string(),
  sign_in: z.string(),
  /** What it can do on this server: connect, sync, webhook, write. */
  abilities: z.array(z.string()),
  events: z.array(z.string()),
  resources: z
    .object({
      one: z.string(),
      many: z.string(),
      /** Where one is seen at the provider; `{}` stands for its name. */
      url: z.string().nullable(),
      per_team: z.boolean(),
      /** A team that chose nothing takes all of them; otherwise none (Slack, Sentry). */
      default_all: z.boolean().default(true),
    })
    .nullable(),
  settings: z.array(z.string()),
  link_hosts: z.array(z.string()),
  /** A settings page of its own (`github`). */
  page: z.string().nullable(),
  webhook_path: z.string().nullable(),
});

/** Every connector the server knows. */
export const connectorList = z.object({
  background: z.boolean(),
  connectors: z.array(
    z.object({
      connector: connectorDescription,
      configured: z.boolean(),
      connections: z.number(),
      revoked: z.number(),
    }),
  ),
});

/** One connector's connections in the workspace, with each team's choice of its resources. */
export const connection = githubApp.extend({
  connector: connectorDescription,
  /** Each team with the resources it takes; `null` for all. */
  choices: z.array(
    z.object({
      id: z.string(),
      name: z.string(),
      key: z.string(),
      resources: z.array(z.string()).nullable(),
    }),
  ),
  /** Every resource read or chosen. */
  resources: z.array(z.string()),
  /** Names to show for resources whose id is not one (Slack's channels), by id. */
  labels: z.record(z.string(), z.string()).default({}),
});

export const webhooks = z.object({
  configured: z.boolean(),
  webhooks: z.array(
    z.object({
      id: z.string(),
      url: z.string(),
      events: z.array(z.string()),
      enabled: z.boolean(),
      creator_is_admin: z.boolean(),
      waiting: z.number(),
      failed: z.number(),
      latest: z.object({ outcome: z.string(), ok: z.boolean().nullable() }).nullable(),
    }),
  ),
});

export const agentRun = z.object({
  id: z.string(),
  prompt: z.string(),
  status: z.enum(["queued", "running", "waiting", "done", "failed", "cancelled"]),
  summary: z.string().nullable(),
  problem: z.string().nullable(),
  created_by: z.string(),
  created_at: z.number(),
  /** The limit that ended the run, by name. */
  stopped_by: z.string().nullable(),
  cost_credits: z.number().optional(),
  /** It is about an issue the viewer cannot read: its words are held back. */
  hidden: z.boolean(),
});

/** Who may have an agent read and link pull requests; admins always may. */
export const pullAccess = z.enum(["github_teams", "members", "admins"]);

/** One limit of the workspace's agents. */
export const limit = z.object({
  key: z.string(),
  /** The one that holds. */
  value: z.number(),
  /** What the workspace set itself, if it did. */
  own: z.number().nullable(),
  default: z.number(),
  min: z.number(),
  /** The most the server's operator allows. */
  max: z.number(),
});

/** Something an agent waits to do. */
export const approval = z.object({
  id: z.string(),
  why: z.string(),
  tool: z.string(),
  run_id: z.string().nullable(),
  summary: z.string(),
  effect: z.enum(["read", "write", "destructive", "external"]),
  rows: z.number(),
  requested_for: z.string(),
  requested_name: z.string().nullable(),
  created_at: z.number(),
  expires_at: z.number(),
  hidden: z.boolean(),
  // The tool's arguments, from the review queue only.
  input: z.record(z.string(), z.unknown()).nullish(),
  // What it would change, in words; absent where the server has none to show.
  diff: z
    .array(z.object({ field: z.string(), from: z.string().nullish(), to: z.string().nullish() }))
    .nullish(),
});

/** What agents asked and did, as the person may see it. */
export const agents = z.object({
  settings: z.object({
    enabled: z.boolean(),
    confirm_writes: z.boolean(),
    per_run: z.number(),
    per_hour: z.number(),
    batch: z.number(),
    pull_request_access: pullAccess,
    // Absent from a server without the rule.
    link_without_approval: z.boolean().optional(),
    allowed_domains: z.array(z.string()).optional(),
    limits: z.array(limit),
  }),
  /** Why no run can be started here; null when one can. */
  runs_unavailable: z.string().nullable(),
  model: z.string().nullable(),
  approvals: z.array(approval),
  calls: z.array(
    z.object({
      id: z.string(),
      tool: z.string(),
      status: z.string(),
      run_id: z.string().nullable(),
      summary: z.string().nullable(),
      problem: z.string().nullable(),
      on_behalf_of: z.string(),
      on_behalf_name: z.string().nullable(),
      can_undo: z.boolean(),
      hidden: z.boolean(),
      signature: signature.nullish(),
      created_at: z.number(),
    }),
  ),
  runs: z.array(agentRun),
});

export const agentRunDetail = z.object({
  id: z.string(),
  status: agentRun.shape.status,
  model: z.string(),
  turns: z.number(),
  tokens: z.number(),
  cost_credits: z.number().optional(),
  /** Time worked, without the waits for approval. */
  working_ms: z.number(),
  /** The limits a run is held to now. */
  limits: z.object({
    run_turns: z.number(),
    run_tokens: z.number(),
    /** In credits, under its old name. */
    run_cost_cents: z.number(),
    run_cost_credits: z.number().optional(),
    run_minutes: z.number(),
  }),
  said: z.array(z.object({ role: z.string(), text: z.string() })),
  /** Null to a reader who may not see the whole session. */
  recap: recap.nullish(),
});

/** The answer to a decision: taken, or the thing changed and must be looked at again. */
export const decided = z.object({ decided: z.enum(["taken", "changed"]) });

export const secret = z.object({ secret: z.string() });
export const newToken = z.object({ token: z.string() });
export const newConnection = z.object({ webhook_url: z.string(), secret: z.string() });
export const connectAddress = z.object({ url: z.url() });

export const adminQueries = {
  invitations: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "invitations"],
      queryFn: () =>
        core(
          "GET",
          `/workspaces/${ws}/invitations`,
          z.object({ invitations: z.array(invitation) }),
        ),
    }),
  tokens: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "tokens"],
      queryFn: () => core("GET", `/workspaces/${ws}/tokens`, z.object({ tokens: z.array(token) })),
    }),
  github: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "github"],
      queryFn: () => core("GET", `/workspaces/${ws}/github`, github),
    }),
  githubApp: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "github-app"],
      queryFn: () => core("GET", `/workspaces/${ws}/integrations/github`, githubApp),
      // Syncs happen on their own.
      refetchInterval: (query) => (query.state.data?.connections.length ? 5_000 : false),
    }),
  connectors: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "connectors"],
      queryFn: () => core("GET", `/workspaces/${ws}/connectors`, connectorList),
    }),
  connection: (ws: string, provider: string) =>
    queryOptions({
      queryKey: ["admin", ws, "connection", provider],
      queryFn: () =>
        core("GET", `/workspaces/${ws}/integrations/${encodeURIComponent(provider)}`, connection),
      refetchInterval: (query) => (query.state.data?.connections.length ? 5_000 : false),
    }),
  agents: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "agents"],
      queryFn: () => core("GET", `/workspaces/${ws}/ai`, agents),
      // Runs move on their own; otherwise a slow look for new requests.
      refetchInterval: (query) =>
        query.state.data?.runs.some((r) => ["queued", "running", "waiting"].includes(r.status))
          ? 3_000
          : 15_000,
    }),
  agentRun: (ws: string, run: string) =>
    queryOptions({
      queryKey: ["admin", ws, "agents", run],
      queryFn: () => core("GET", `/workspaces/${ws}/ai/runs/${run}`, agentRunDetail),
      // A run that ended says nothing more.
      refetchInterval: (query) => {
        const status = query.state.data?.status;
        return status && !["queued", "running", "waiting"].includes(status) ? false : 3_000;
      },
    }),
  webhooks: (ws: string) =>
    queryOptions({
      queryKey: ["admin", ws, "webhooks"],
      queryFn: () => core("GET", `/workspaces/${ws}/webhooks`, webhooks),
      // Deliveries move on their own.
      refetchInterval: 10_000,
    }),
};

/** One administration write; the page's lists are read again afterwards. */
export function useAdminAction<Input, Output>(ws: string, run: (input: Input) => Promise<Output>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: run,
    onSettled: () => client.invalidateQueries({ queryKey: ["admin", ws] }),
  });
}

/** For writes whose answer nobody reads. */
export const done = (method: "POST" | "PUT" | "DELETE", path: string, body?: unknown) =>
  core(method, path, anything, body);
