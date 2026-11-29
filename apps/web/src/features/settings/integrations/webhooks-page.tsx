import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton, CopyBlock, TextInput } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { adminQueries, done, secret as secretAnswer, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";

const EVENTS = ["issue", "comment", "project"];

export function WebhooksPage() {
  const { id: ws } = useWorkspace();
  const query = useQuery(adminQueries.webhooks(ws));
  const [secret, setSecret] = useState<string | null>(null);
  const change = useAdminAction(ws, ({ id, ...body }: { id: string; enabled: boolean }) =>
    done("PUT", `/workspaces/${ws}/webhooks/${id}`, body),
  );
  const remove = useAdminAction(ws, (id: string) =>
    done("DELETE", `/workspaces/${ws}/webhooks/${id}`),
  );
  const test = useAdminAction(ws, (id: string) =>
    done("POST", `/workspaces/${ws}/webhooks/${id}/test`),
  );
  const rotate = useAdminAction(ws, (id: string) =>
    core("POST", `/workspaces/${ws}/webhooks/${id}/secret`, secretAnswer),
  );
  const hooks = query.data?.webhooks ?? [];

  return (
    <SettingsPage
      title="Webhooks"
      description="The server posts a signed event to your address when something changes."
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {query.data && !query.data.configured && (
        <p className="text-fg-tertiary">
          The server has no secret key, so webhooks are turned off.
        </p>
      )}
      {query.data?.configured && <NewWebhook onSecret={setSecret} />}
      {secret && <CopyBlock label="Signing secret" value={secret} />}
      <Section title="Addresses">
        <List empty={query.isPending ? "Loading..." : "No webhooks"}>
          {hooks.map((hook) => (
            <Row key={hook.id}>
              <div className="mr-auto min-w-0">
                <p className="truncate font-mono text-xs text-fg">{hook.url}</p>
                <p className="text-xs text-fg-tertiary">
                  {hook.events.join(", ")}
                  {hook.latest && ` · last: ${hook.latest.outcome}`}
                  {hook.failed > 0 && ` · ${hook.failed} given up`}
                  {!hook.creator_is_admin && " · paused: its creator is no longer an admin"}
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                disabled={!hook.enabled}
                onClick={() => test.mutate(hook.id)}
              >
                Test
              </Button>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => rotate.mutate(hook.id, { onSuccess: (r) => setSecret(r.secret) })}
              >
                New secret
              </Button>
              <ConfirmButton
                title="Delete this webhook?"
                description={hook.url}
                confirm="Delete webhook"
                onConfirm={() => remove.mutate(hook.id)}
                trigger={(open) => (
                  <Button variant="ghost" size="sm" onClick={open}>
                    Delete
                  </Button>
                )}
              />
              <Switch
                aria-label={`Send to ${hook.url}`}
                checked={hook.enabled}
                onCheckedChange={(enabled) => change.mutate({ id: hook.id, enabled })}
              />
            </Row>
          ))}
        </List>
      </Section>
    </SettingsPage>
  );
}

const registered = z.object({ secret: z.string() });

function NewWebhook({ onSecret }: { onSecret: (secret: string) => void }) {
  const { id: ws } = useWorkspace();
  const [url, setUrl] = useState("");
  const [events, setEvents] = useState<string[]>(["issue"]);
  const add = useAdminAction(ws, () =>
    core("POST", `/workspaces/${ws}/webhooks`, registered, { url, events }),
  );
  return (
    <form
      className="flex flex-wrap items-center gap-3"
      onSubmit={(e) => {
        e.preventDefault();
        add.mutate(undefined, {
          onSuccess: (r) => {
            onSecret(r.secret);
            setUrl("");
          },
        });
      }}
    >
      <TextInput
        aria-label="Address of the new webhook"
        type="url"
        placeholder="https://example.com/hooks/tracklet"
        className="flex-1"
        value={url}
        onChange={(e) => setUrl(e.target.value)}
      />
      {EVENTS.map((event) => (
        <label key={event} className="flex items-center gap-1.5 text-fg-secondary">
          <input
            type="checkbox"
            className="accent-brand"
            checked={events.includes(event)}
            onChange={() =>
              setEvents(
                events.includes(event) ? events.filter((x) => x !== event) : [...events, event],
              )
            }
          />
          {event}
        </label>
      ))}
      <Button type="submit" disabled={!url || events.length === 0 || add.isPending}>
        Add webhook
      </Button>
    </form>
  );
}
