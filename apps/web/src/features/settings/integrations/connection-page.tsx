/** One connector's screen, drawn from its description (ADR 0030): connect, its connections, and
 * which of its resources each team takes. A connector with a page of its own (GitHub) links to it
 * for what only it has. */
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { List, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";
import { adminQueries, connectAddress, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";
import { ConnectionRow, type Shown } from "./connection-row";
import { TeamRule } from "./github-page";
import { TeamResources } from "./team-resources";

export function ConnectionPage({
  provider,
  returned,
}: {
  provider: string;
  /** What the connect flow came back with. */
  returned?: { connected?: string; problem?: string };
}) {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.connection(ws, provider));
  const connect = useAdminAction(ws, () =>
    core(
      "POST",
      `/workspaces/${ws}/integrations/${encodeURIComponent(provider)}/connect`,
      connectAddress,
    ),
  );
  const status = query.data;
  const described = status?.connector;
  const start = () =>
    connect.mutate(undefined, { onSuccess: ({ url }) => window.location.assign(url) });
  const shown: Shown | null = described
    ? {
        provider,
        name: described.name,
        words: described.resources ?? { one: "resource", many: "resources" },
        url: described.resources?.url ?? null,
        syncs: described.abilities.includes("sync"),
        labels: status?.labels,
      }
    : null;

  return (
    <SettingsPage
      title={described?.name ?? "Connection"}
      crumbs={["Connections"]}
      description={described?.summary}
      actions={
        status?.configured && (
          <Button disabled={connect.isPending} onClick={start}>
            {status.connections.length ? "Connect another account" : "Connect an account"}
          </Button>
        )
      }
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {returned?.connected && (
        <p role="status" className="text-fg-secondary">
          Connected {returned.connected}.
        </p>
      )}
      {returned?.problem && (
        <p role="alert" className="text-danger">
          {returned.problem}
        </p>
      )}
      {connect.error && (
        <p role="alert" className="text-danger">
          {errorMessage(connect.error)}
        </p>
      )}
      {status && described && shown && (
        <>
          {!status.configured && (
            <p className="text-fg-tertiary">
              This server is not set up for {described.name}
              {described.settings.length > 0 && ` (it needs ${described.settings.join(", ")})`}.
            </p>
          )}
          {described.page && (
            <p className="text-fg-tertiary">
              {described.name} has more settings on{" "}
              <Link
                to="/$slug/settings/github"
                params={{ slug }}
                className="text-fg underline underline-offset-2"
              >
                its own page
              </Link>
              .
            </p>
          )}
          {!status.background && shown.syncs && status.connections.length > 0 && (
            <p className="text-xs text-warn">
              This server runs no background work, so connections do not sync.
            </p>
          )}
          {status.delayed_since !== null && (
            <p role="status" className="text-xs text-warn">
              Connections are delayed since {ago(status.delayed_since)}.
            </p>
          )}
          <Section title="Accounts">
            <List empty="No account is connected">
              {status.connections.map((c) => (
                <ConnectionRow
                  key={c.id}
                  connection={c}
                  shown={shown}
                  reconnect={status.configured ? start : undefined}
                  connecting={connect.isPending}
                />
              ))}
            </List>
          </Section>
          {/* Code connections share GitHub's team rules; one without its own page shows them. */}
          {!described.page && status.teams.length > 0 && (
            <Section
              title="Teams"
              description={`Which teams ${described.name} may move, and where to. GitHub uses the same rules.`}
            >
              <List empty="No teams">
                {status.teams.map((team) => (
                  <TeamRule key={team.id} team={team} />
                ))}
              </List>
            </Section>
          )}
          {described.resources?.per_team && status.choices.length > 0 && (
            <TeamResources
              provider={provider}
              words={described.resources}
              known={status.resources}
              labels={status.labels}
              defaultAll={described.resources.default_all}
              audience={described.id === "slack"}
              teams={status.choices}
            />
          )}
        </>
      )}
    </SettingsPage>
  );
}
