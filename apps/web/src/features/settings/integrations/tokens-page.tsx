import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton, CopyBlock, Field } from "@/components/tracklet/form";
import { List, Row, Section } from "@/components/tracklet/page";
import { Button, buttonVariants } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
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
    <Section title={t("integrations.tokens.automation.title")}>
      <p className="text-fg-secondary">{t("integrations.tokens.automation.description")}</p>
      <Field label={t("common.name")}>
        {(id) => (
          <Input id={id} className="w-56" value={name} onChange={(e) => setName(e.target.value)} />
        )}
      </Field>
      <div>
        <Button disabled={make.isPending} onClick={() => make.mutate(undefined)}>
          {make.isPending
            ? t("integrations.tokens.creating")
            : key
              ? t("integrations.tokens.createAnother")
              : t("integrations.tokens.createKey")}
        </Button>
      </div>
      {key && (
        <>
          <CopyBlock
            label={t("integrations.tokens.automation.key")}
            value={key}
            shown={`${key.slice(0, 8)}…`}
          />
          <p className="text-xs text-fg-tertiary">{t("integrations.tokens.copyNow")}</p>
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
      title={t("settings.apiTokens")}
      description={t("integrations.tokens.description")}
      actions={
        <Link to="/$slug/settings/connect" params={{ slug }} className={buttonVariants()}>
          {t("integrations.tokens.newKey")}
        </Link>
      }
    >
      <Section title={t("integrations.tokens.keys")}>
        <List
          empty={
            query.error
              ? errorMessage(query.error)
              : query.isPending
                ? t("common.loading")
                : t("integrations.tokens.none")
          }
        >
          {tokens.map((token) => (
            <Row key={token.id}>
              <div className="min-w-0 flex-1 basis-40">
                <p className="flex items-center gap-2">
                  <span className="truncate font-medium text-fg">
                    {token.name || t("integrations.tokens.unnamed")}
                  </span>
                  <span className="shrink-0 rounded-full border border-strong px-2 text-xs text-fg-secondary">
                    {token.kind === "agent"
                      ? t("integrations.tokens.agent")
                      : t("integrations.tokens.personal")}
                  </span>
                </p>
                <p className="text-xs text-fg-tertiary">
                  {token.agent_name ?? token.owner} · {token.scopes}
                </p>
                <p className="text-xs text-fg-tertiary">
                  {t("integrations.tokens.made", { date: formatDate(token.created_at) })} ·{" "}
                  {token.last_used_at
                    ? t("integrations.tokens.used", { time: ago(token.last_used_at) })
                    : t("integrations.tokens.neverUsed")}
                </p>
              </div>
              <ConfirmButton
                title={t("integrations.tokens.revoke.title", { name: token.name })}
                description={t("integrations.tokens.revoke.description")}
                confirm={t("integrations.tokens.revoke.confirm")}
                onConfirm={() => revoke.mutate(token.id)}
                trigger={(open) => (
                  <Button variant="ghost" size="sm" onClick={open}>
                    {t("integrations.tokens.revoke")}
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
