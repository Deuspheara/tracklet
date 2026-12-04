import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton, CopyBlock, Field } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useWorkspace } from "@/features/workspace/context";
import { ago, formatDate } from "@/lib/dates";
import { adminQueries, done, newToken, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";

/** What a key for an automation tool may do: read and change issues, comment and subscribe. */
export const AUTOMATION_SCOPES = "read write comment webhooks";

/** A key for n8n or a script that subscribes to events. It lives only in this component. */
function AutomationKey({ ws }: { ws: string }) {
  const [name, setName] = useState("n8n");
  const [key, setKey] = useState<string | null>(null);
  const make = useAdminAction(ws, async () => {
    const made = await core("POST", `/workspaces/${ws}/tokens`, newToken, {
      name: name.trim() || "Automation",
      scopes: AUTOMATION_SCOPES,
    });
    setKey(made.token);
  });
  return (
    <Section title="Key for an automation tool">
      <p className="text-fg-secondary">
        For n8n or a script that listens for changes. It acts as you, reads and changes issues, and
        may subscribe to events. Zapier and Make connect with “Connect” instead of a key.
      </p>
      <Field label="Name">
        {(id) => (
          <Input id={id} className="w-56" value={name} onChange={(e) => setName(e.target.value)} />
        )}
      </Field>
      <div>
        <Button disabled={make.isPending} onClick={() => make.mutate(undefined)}>
          {make.isPending ? "Creating..." : key ? "Create another" : "Create key"}
        </Button>
      </div>
      {key && (
        <>
          <CopyBlock label="Automation key" value={key} shown={`${key.slice(0, 8)}…`} />
          <p className="text-xs text-fg-tertiary">Copy it now: the key is not shown again.</p>
        </>
      )}
    </Section>
  );
}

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
                  {t.kind === "agent" ? "Agent" : "Personal"} · {t.agent_name ?? t.owner} ·{" "}
                  {t.scopes} · made {formatDate(t.created_at)} ·{" "}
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
      <AutomationKey ws={ws} />
    </SettingsPage>
  );
}
