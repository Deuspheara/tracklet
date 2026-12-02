/** The GitHub App on the GitHub settings page: connect, what each connection is doing, remove. */
import { useQuery } from "@tanstack/react-query";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { List, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";
import { adminQueries, connectAddress, useAdminAction } from "../admin-api";
import { ConnectionRow, type Shown } from "./connection-row";

/** GitHub as its connections show it. */
const GITHUB: Shown = {
  provider: "github",
  name: "GitHub",
  words: { one: "repository", many: "repositories" },
  url: "https://github.com/{}",
  syncs: true,
};

export function GithubAppSection() {
  const { id: ws } = useWorkspace();
  const query = useQuery(adminQueries.githubApp(ws));
  const connect = useAdminAction(ws, () =>
    core("POST", `/workspaces/${ws}/integrations/github/connect`, connectAddress),
  );
  const app = query.data;
  const start = (_: undefined) =>
    connect.mutate(undefined, {
      onSuccess: ({ url }) => window.location.assign(url),
    });
  if (query.error) {
    return (
      <p role="alert" className="text-danger">
        {errorMessage(query.error)}
      </p>
    );
  }
  // A server without the app, and nothing connected: the page offers the webhook alone.
  if (!app || (!app.configured && !app.connections.length)) return null;
  return (
    <Section
      title="GitHub App"
      description="Pull requests are read from the repositories you choose, even when a delivery is lost."
      actions={
        app.configured && (
          <Button disabled={connect.isPending} onClick={() => start(undefined)}>
            {app.connections.length ? "Connect another account" : "Connect an account"}
          </Button>
        )
      }
    >
      {connect.error && (
        <p role="alert" className="text-danger">
          {errorMessage(connect.error)}
        </p>
      )}
      {!app.background && (
        <p className="text-xs text-warn">
          This server runs no background work, so connections do not sync.
        </p>
      )}
      {app.delayed_since !== null && (
        <p role="status" className="text-xs text-warn">
          Integrations are delayed since {ago(app.delayed_since)}.
        </p>
      )}
      <List empty="No account is connected">
        {app.connections.map((connection) => (
          <ConnectionRow
            key={connection.id}
            connection={connection}
            shown={GITHUB}
            reconnect={app.configured ? () => start(undefined) : undefined}
            connecting={connect.isPending}
          />
        ))}
      </List>
    </Section>
  );
}
