import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import type { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton, CopyBlock, Select } from "@/components/tracklet/form";
import { List, Row, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";
import {
  adminQueries,
  done,
  type github,
  newConnection,
  secret as secretAnswer,
  useAdminAction,
} from "../admin-api";
import { SettingsPage } from "../settings-page";
import { GithubAppSection } from "./github-app-section";

type Team = z.infer<typeof github>["teams"][number];

const MOVES = [
  { field: "on_start", label: "Branch or draft" },
  { field: "on_review", label: "Review" },
  { field: "on_merge", label: "Merged" },
] as const;

export function GithubPage({
  returned,
}: {
  /** What the connect flow came back with. */
  returned?: { connected?: string; problem?: string };
}) {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.github(ws));
  /** The signing secret, shown only right after it is made. */
  const [secret, setSecret] = useState<string | null>(null);
  const connect = useAdminAction(ws, () => core("POST", `/workspaces/${ws}/github`, newConnection));
  const rotate = useAdminAction(ws, () =>
    core("POST", `/workspaces/${ws}/github/secret`, secretAnswer),
  );
  const disconnect = useAdminAction(ws, () => done("DELETE", `/workspaces/${ws}/github`));
  const status = query.data;
  const app = useQuery(adminQueries.githubApp(ws)).data;
  // The rules are the workspace's, whichever way GitHub reaches it.
  const teams = status?.connected ? status.teams : (app?.teams ?? []);

  return (
    <SettingsPage
      title="GitHub"
      description="Branches, pull requests and commits show on the issues they name, and move them."
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {returned?.connected && (
        <p role="status" className="text-fg-secondary">
          Connected {returned.connected}. Enable the teams GitHub may move.
        </p>
      )}
      {returned?.problem && (
        <p role="alert" className="text-danger">
          {returned.problem}
        </p>
      )}
      <GithubAppSection />
      {teams.length > 0 && (
        <Section
          title="Teams"
          description="Which teams GitHub may move, and where to. It covers every connected repository."
          actions={
            <Link
              to="/$slug/settings/agents"
              params={{ slug }}
              className="text-xs text-fg-tertiary underline underline-offset-2 hover:text-fg"
            >
              Who reaches pull requests through agents
            </Link>
          }
        >
          <List empty="No teams">
            {teams.map((team) => (
              <TeamRule key={team.id} team={team} />
            ))}
          </List>
        </Section>
      )}
      {status && !status.configured && (
        <p className="text-fg-tertiary">
          The server has no secret key, so webhooks are turned off.
        </p>
      )}
      {status?.configured && !status.connected && (
        <Section
          title="Repository webhook"
          description="One repository tells Tracklet of its branches, pull requests and commits."
        >
          <div>
            <Button
              variant="outline"
              disabled={connect.isPending}
              onClick={() => connect.mutate(undefined, { onSuccess: (c) => setSecret(c.secret) })}
            >
              Add a webhook
            </Button>
          </div>
        </Section>
      )}
      {status?.connected && (
        <>
          <Section
            title="Webhook"
            description="Add this in the repository's settings, content type application/json, with the secret."
          >
            <CopyBlock label="Webhook address" value={status.webhook_url ?? ""} />
            {secret && <CopyBlock label="Secret" value={secret} />}
            {status.local_only && (
              <p className="text-xs text-warn">This address cannot be reached from the internet.</p>
            )}
            <List empty="">
              {[
                <Setting
                  key="last"
                  title="Last delivery"
                  description={status.last_delivery ?? "Nothing received yet"}
                >
                  <span className="text-xs text-fg-tertiary">
                    {status.last_delivery_at ? ago(status.last_delivery_at) : ""}
                  </span>
                </Setting>,
                <Setting key="secret" title="Secret" description="A new one replaces the old.">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      rotate.mutate(undefined, { onSuccess: (r) => setSecret(r.secret) })
                    }
                  >
                    New secret
                  </Button>
                </Setting>,
              ]}
            </List>
          </Section>
          <div>
            <ConfirmButton
              title="Remove the webhook?"
              description="Deliveries are refused from now on. Links already on issues stay."
              confirm="Remove"
              onConfirm={() => disconnect.mutate(undefined)}
              trigger={(open) => (
                <Button variant="destructive" onClick={open}>
                  Remove the webhook
                </Button>
              )}
            />
          </div>
        </>
      )}
    </SettingsPage>
  );
}

/** One team's rule: whether code connections (GitHub, GitLab) may move it, and where to. */
export function TeamRule({ team }: { team: Team }) {
  const { id: ws } = useWorkspace();
  const change = useAdminAction(ws, (body: object) =>
    done("PUT", `/workspaces/${ws}/github/teams/${team.id}`, { enabled: team.enabled, ...body }),
  );
  return (
    <Row>
      <span className="mr-auto font-medium text-fg">{team.name}</span>
      <Switch
        aria-label={`GitHub for ${team.name}`}
        checked={team.enabled}
        onCheckedChange={(enabled) => change.mutate({ enabled })}
      />
      {team.enabled && (
        <div className="flex w-full flex-wrap gap-x-4 gap-y-2 pb-1">
          {MOVES.map((move) => (
            // biome-ignore lint/a11y/noLabelWithoutControl: the Select inside is the control
            <label key={move.field} className="flex items-center gap-1.5 text-xs text-fg-tertiary">
              {move.label}
              <Select
                value={team[move.field] ?? ""}
                onChange={(e) => change.mutate({ [move.field]: e.target.value || null })}
              >
                <option value="">Leave as is</option>
                {team.states
                  .filter((s) => s.kind !== 4)
                  .map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.name}
                    </option>
                  ))}
              </Select>
            </label>
          ))}
        </div>
      )}
    </Row>
  );
}
