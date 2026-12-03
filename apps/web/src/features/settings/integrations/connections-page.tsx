/** Settings → Connections: every connector the server knows, drawn from its description. */
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { List, Row } from "@/components/tracklet/page";
import { useWorkspace } from "@/features/workspace/context";
import { adminQueries } from "../admin-api";
import { SettingsPage } from "../settings-page";

/** What a connector's line says of the workspace's connections. */
export function standingLine(c: {
  configured: boolean;
  connections: number;
  revoked: number;
}): string {
  if (c.revoked > 0) return `${c.revoked} lost access`;
  if (c.connections > 0) return c.connections === 1 ? "Connected" : `${c.connections} connected`;
  return c.configured ? "Not connected" : "Not set up on this server";
}

export function ConnectionsPage() {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.connectors(ws));
  const list = query.data;
  return (
    <SettingsPage
      title="Connections"
      description="Products this workspace reads from and writes to. Each has its own settings."
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {list && !list.background && (
        <p className="text-xs text-warn">
          This server runs no background work, so connections do not sync.
        </p>
      )}
      {list && (
        <List empty="This server offers no connections">
          {list.connectors.map((c) => (
            <Row key={c.connector.id} className="p-0">
              <Link
                to="/$slug/settings/connections/$provider"
                params={{ slug, provider: c.connector.id }}
                className="flex min-h-12 w-full items-center gap-3 px-4 py-2 hover:bg-row-hover"
              >
                <span className="min-w-0 flex-1">
                  <span className="block font-medium text-fg">{c.connector.name}</span>
                  <span className="block text-xs text-fg-tertiary">{c.connector.summary}</span>
                </span>
                <span
                  className={c.revoked > 0 ? "text-xs text-danger" : "text-xs text-fg-tertiary"}
                >
                  {standingLine(c)}
                </span>
                <ChevronRight size={14} className="text-fg-meta" aria-hidden />
              </Link>
            </Row>
          ))}
        </List>
      )}
    </SettingsPage>
  );
}
