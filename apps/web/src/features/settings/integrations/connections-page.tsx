/** Settings → Connections: every connector the server knows, drawn from its description. */

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { ChevronRight } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { List, Row } from "@/components/tracklet/page";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { adminQueries } from "../admin-api";
import { SettingsPage } from "../settings-page";

/** What a connector's line says of the workspace's connections. */
export function standingLine(c: {
  configured: boolean;
  connections: number;
  revoked: number;
}): string {
  if (c.revoked > 0) return t("integrations.standing.lost", { count: c.revoked });
  if (c.connections > 0) return t("integrations.standing.connected", { count: c.connections });
  return c.configured ? t("integrations.standing.none") : t("integrations.standing.notSetUp");
}

export function ConnectionsPage() {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.connectors(ws));
  const list = query.data;
  return (
    <SettingsPage
      title={t("settings.connections")}
      description={t("integrations.connections.description")}
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {list && !list.background && (
        <p className="text-xs text-warn">{t("integrations.noBackground")}</p>
      )}
      {list && (
        <List empty={t("integrations.connections.empty")}>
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
