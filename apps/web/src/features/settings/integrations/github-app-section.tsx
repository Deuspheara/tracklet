/** The GitHub App on the GitHub settings page: connect, what each connection is doing, remove. */
import { useQuery } from "@tanstack/react-query";
import { cn } from "cn";
import { ChevronRight } from "lucide-react";
import { useState } from "react";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ago } from "@/lib/dates";
import { adminQueries, connectAddress, done, useAdminAction } from "../admin-api";
import { type Connection, standing, summary, type Tone } from "./github-app-status";

const TONES: Record<Tone, string> = {
  good: "text-fg-secondary",
  quiet: "text-fg-tertiary",
  bad: "text-danger",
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
            reconnect={app.configured ? () => start(undefined) : undefined}
            connecting={connect.isPending}
          />
        ))}
      </List>
    </Section>
  );
}

function ConnectionRow({
  connection,
  reconnect,
  connecting,
}: {
  connection: Connection;
  /** Connect again, where the server has the app. */
  reconnect?: () => void;
  connecting: boolean;
}) {
  const { id: ws } = useWorkspace();
  const [listed, setListed] = useState(false);
  const path = `/workspaces/${ws}/integrations/github/${connection.id}`;
  const sync = useAdminAction(ws, () => done("POST", `${path}/sync`));
  const disconnect = useAdminAction(ws, () => done("DELETE", path));
  const { label, tone } = standing(connection);
  const failed = sync.error ?? disconnect.error;
  return (
    <Row>
      <div className="min-w-0 flex-1 basis-64">
        <p className="font-medium text-fg">
          {connection.account} <span className={cn("text-xs", TONES[tone])}>{label}</span>
        </p>
        <p className="text-xs text-fg-tertiary">{summary(connection)}</p>
        {connection.repositories.length > 0 && (
          <button
            type="button"
            aria-expanded={listed}
            onClick={() => setListed(!listed)}
            className="-ml-1 flex items-center gap-1 rounded-md px-1 text-xs text-fg-tertiary hover:bg-row-hover hover:text-fg"
          >
            <ChevronRight size={12} className={cn(listed && "rotate-90")} aria-hidden />
            Repositories
          </button>
        )}
        {connection.problem && <p className="text-xs text-danger">{connection.problem}</p>}
        {failed && (
          <p role="alert" className="text-xs text-danger">
            {errorMessage(failed)}
          </p>
        )}
      </div>
      {connection.revoked ? (
        reconnect && (
          <Button variant="outline" size="sm" disabled={connecting} onClick={reconnect}>
            Connect again
          </Button>
        )
      ) : (
        <Button
          variant="outline"
          size="sm"
          disabled={sync.isPending}
          onClick={() => sync.mutate(undefined)}
        >
          Sync now
        </Button>
      )}
      <ConfirmButton
        title={`Disconnect ${connection.account}?`}
        description="The app is removed from the account on GitHub. Links already on issues stay."
        confirm="Disconnect"
        onConfirm={() => disconnect.mutate(undefined)}
        trigger={(open) => (
          <Button variant="destructive" size="sm" onClick={open}>
            Disconnect
          </Button>
        )}
      />
      {listed && (
        <ul
          aria-label={`Repositories of ${connection.account}`}
          className="flex w-full flex-col border-t border-subtle pt-1"
        >
          {connection.repositories.map((repository) => (
            <li key={repository}>
              <a
                href={`https://github.com/${repository}`}
                target="_blank"
                rel="noreferrer"
                className="block rounded-md px-1 py-1 font-mono text-xs text-fg-secondary hover:bg-row-hover"
              >
                {repository}
              </a>
            </li>
          ))}
        </ul>
      )}
    </Row>
  );
}
