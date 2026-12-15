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
import { t } from "@/i18n";
import { adminQueries, done, secret as secretAnswer, useAdminAction } from "../admin-api";
import { SettingsPage } from "../settings-page";

const EVENTS = ["issue", "comment", "project"];

/** An event as it is shown; the server's own name for one this page does not know. */
function eventName(event: string): string {
  if (event === "issue") return t("integrations.webhooks.event.issue");
  if (event === "comment") return t("integrations.webhooks.event.comment");
  if (event === "project") return t("integrations.webhooks.event.project");
  return event;
}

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
      crumbs={[t("settings.connections")]}
      title={t("settings.webhooks")}
      description={t("integrations.webhooks.description")}
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {query.data && !query.data.configured && (
        <p className="text-fg-tertiary">{t("integrations.github.noSecretKey")}</p>
      )}
      {query.data?.configured && <NewWebhook onSecret={setSecret} />}
      {secret && <CopyBlock label={t("integrations.webhooks.signingSecret")} value={secret} />}
      {!query.error && (
        <Section title={t("integrations.webhooks.addresses")}>
          <List empty={query.isPending ? t("common.loading") : t("integrations.webhooks.none")}>
            {hooks.map((hook) => (
              <Row key={hook.id}>
                <div className="mr-auto min-w-0">
                  <p className="truncate font-mono text-xs text-fg">{hook.url}</p>
                  <p className="text-xs text-fg-tertiary">
                    {hook.events.map(eventName).join(", ")}
                    {hook.latest &&
                      ` · ${t("integrations.webhooks.last", { outcome: hook.latest.outcome })}`}
                    {hook.failed > 0 &&
                      ` · ${t("integrations.webhooks.givenUp", { count: hook.failed })}`}
                    {!hook.creator_is_admin && ` · ${t("integrations.webhooks.paused")}`}
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={!hook.enabled}
                  onClick={() => test.mutate(hook.id)}
                >
                  {t("integrations.webhooks.test")}
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => rotate.mutate(hook.id, { onSuccess: (r) => setSecret(r.secret) })}
                >
                  {t("integrations.github.newSecret")}
                </Button>
                <ConfirmButton
                  title={t("integrations.webhooks.delete.title")}
                  description={hook.url}
                  confirm={t("integrations.webhooks.delete.confirm")}
                  onConfirm={() => remove.mutate(hook.id)}
                  trigger={(open) => (
                    <Button variant="ghost" size="sm" onClick={open}>
                      {t("common.delete")}
                    </Button>
                  )}
                />
                <Switch
                  aria-label={t("integrations.webhooks.sendTo", { url: hook.url })}
                  checked={hook.enabled}
                  onCheckedChange={(enabled) => change.mutate({ id: hook.id, enabled })}
                />
              </Row>
            ))}
          </List>
        </Section>
      )}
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
        aria-label={t("integrations.webhooks.newAddress")}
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
          {eventName(event)}
        </label>
      ))}
      <Button type="submit" disabled={!url || events.length === 0 || add.isPending}>
        {t("integrations.webhooks.add")}
      </Button>
    </form>
  );
}
