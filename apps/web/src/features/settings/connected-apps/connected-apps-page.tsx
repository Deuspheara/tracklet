/** Settings → Connected apps: the apps you allowed to use this workspace as you, what each may do
 * and did lately, and disconnecting one (its tokens and webhooks end at once). */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import {
  listConnectedAppChangesOptions,
  listConnectedAppsOptions,
  listConnectedAppsQueryKey,
  revokeConnectedAppMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import type { ConnectedApp } from "@/api/generated/types.gen";
import { ConfirmButton } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { appOrigin } from "@/features/oauth/scopes";
import { useWorkspace } from "@/features/workspace/context";
import { ago, formatDate } from "@/lib/dates";
import { SettingsPage } from "../settings-page";
import { changeLine, kindLabel } from "./describe";

export function ConnectedAppsPage() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const query = useQuery(listConnectedAppsOptions());
  const revoke = useMutation({
    ...revokeConnectedAppMutation(),
    onSuccess: () => client.invalidateQueries({ queryKey: listConnectedAppsQueryKey() }),
  });
  const apps = (query.data ?? []).filter((a) => a.workspace_id === ws);
  return (
    <SettingsPage
      title="Connected apps"
      description="Apps you allowed to use this workspace as you, by signing in from them. Disconnect one and it stops at once."
    >
      <Section title="Apps">
        <List
          empty={
            query.error
              ? errorMessage(query.error)
              : query.isPending
                ? "Loading..."
                : "No apps connected"
          }
        >
          {apps.map((app) => (
            <AppRow
              key={app.id}
              app={app}
              onRevoke={() => revoke.mutate({ path: { app: app.id } })}
            />
          ))}
        </List>
      </Section>
    </SettingsPage>
  );
}

function AppRow({ app, onRevoke }: { app: ConnectedApp; onRevoke: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <Row>
      <div className="mr-auto min-w-0 flex-1 basis-64">
        <p className="truncate font-medium text-fg">
          {app.name}
          {app.registration === "dynamic" && (
            <span className="ml-2 text-xs font-normal text-fg-tertiary">unverified</span>
          )}
        </p>
        <p className="text-xs text-fg-tertiary">
          {appOrigin(app.domain)} · {kindLabel(app.kind)} · {app.scopes.join(", ")}
        </p>
        <p className="text-xs text-fg-tertiary">
          Connected {formatDate(app.created_at)} ·{" "}
          {app.last_used_at ? `used ${ago(app.last_used_at)}` : "never used"} · {app.changes}{" "}
          {app.changes === 1 ? "change" : "changes"} in 30 days
          {app.webhooks > 0 ? ` · ${app.webhooks} webhook${app.webhooks === 1 ? "" : "s"}` : ""}
        </p>
        {open && <Changes app={app.id} />}
      </div>
      <Button variant="ghost" size="sm" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        {open ? "Hide changes" : "Changes"}
      </Button>
      <ConfirmButton
        title={`Disconnect “${app.name}”?`}
        description="It stops at once: its access ends and its webhooks are removed."
        confirm="Disconnect"
        onConfirm={onRevoke}
        trigger={(show) => (
          <Button variant="ghost" size="sm" onClick={show}>
            Disconnect
          </Button>
        )}
      />
    </Row>
  );
}

function Changes({ app }: { app: string }) {
  const query = useQuery(listConnectedAppChangesOptions({ path: { app } }));
  const changes = query.data ?? [];
  if (query.isPending) return <p className="mt-2 text-xs text-fg-tertiary">Loading...</p>;
  if (query.error) return <p className="mt-2 text-xs text-danger">{errorMessage(query.error)}</p>;
  if (changes.length === 0) {
    return <p className="mt-2 text-xs text-fg-tertiary">No changes lately.</p>;
  }
  return (
    <ul aria-label="Recent changes" className="mt-2 flex flex-col gap-0.5">
      {changes.map((c) => (
        <li key={`${c.model_id}-${c.at}-${c.action}`} className="text-xs text-fg-secondary">
          {changeLine(c.model, c.action)} · {ago(c.at)}
        </li>
      ))}
    </ul>
  );
}
