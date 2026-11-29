import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { errorMessage } from "@/api/errors";
import { ConfirmButton } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { useWorkspace } from "@/features/workspace/context";
import { ago, formatDate } from "@/lib/dates";
import { adminQueries, done, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";

export function TokensPage() {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.tokens(ws));
  const revoke = useAdminAction(ws, (id: string) =>
    done("DELETE", `/workspaces/${ws}/tokens/${id}`),
  );
  const tokens = query.data?.tokens ?? [];
  return (
    <SettingsPage
      title="API tokens"
      description="Keys that scripts and agents use to reach this workspace."
      actions={
        <Button render={<Link to="/$slug/settings/connect" params={{ slug }} />}>New key</Button>
      }
    >
      <Section title="Keys">
        <List
          empty={
            query.error ? errorMessage(query.error) : query.isPending ? "Loading..." : "No keys yet"
          }
        >
          {tokens.map((t) => (
            <Row key={t.id}>
              <div className="mr-auto min-w-0">
                <p className="truncate font-medium text-fg">{t.name || "Unnamed"}</p>
                <p className="text-xs text-fg-tertiary">
                  {t.kind === "agent" ? "Agent" : "Personal"} · {t.owner} · {t.scopes} · made{" "}
                  {formatDate(t.created_at)} ·{" "}
                  {t.last_used_at ? `used ${ago(t.last_used_at)}` : "never used"}
                </p>
              </div>
              <ConfirmButton
                title={`Revoke “${t.name}”?`}
                description="Whatever uses this key stops working at once."
                confirm="Revoke key"
                onConfirm={() => revoke.mutate(t.id)}
                trigger={(open) => (
                  <Button variant="ghost" size="sm" onClick={open}>
                    Revoke
                  </Button>
                )}
              />
            </Row>
          ))}
        </List>
      </Section>
    </SettingsPage>
  );
}
