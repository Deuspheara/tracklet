import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { useState } from "react";
import type { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { ConfirmButton, CopyBlock, Select } from "@/components/tracklet/form";
import { List, Row, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import {
  adminQueries,
  done,
  type github,
  newConnection,
  secret as secretAnswer,
  useAdminAction,
} from "../admin-api";
import { SettingsPage } from "../settings-page";
import { GithubAppSection } from "./github-app-section";

type Team = z.infer<typeof github>["teams"][number];

const MOVES = [
  { field: "on_start", label: t("integrations.github.move.start") },
  { field: "on_review", label: t("integrations.github.move.review") },
  { field: "on_merge", label: t("integrations.github.move.merged") },
] as const;

export function GithubPage({
  returned,
}: {
  /** What the connect flow came back with. */
  returned?: { connected?: string; problem?: string };
}) {
  const { id: ws, slug } = useWorkspace();
  const query = useQuery(adminQueries.github(ws));
  /** The signing secret, shown only right after it is made. */
  const [secret, setSecret] = useState<string | null>(null);
  const connect = useAdminAction(ws, () => core("POST", `/workspaces/${ws}/github`, newConnection));
  const rotate = useAdminAction(ws, () =>
    core("POST", `/workspaces/${ws}/github/secret`, secretAnswer),
  );
  const disconnect = useAdminAction(ws, () => done("DELETE", `/workspaces/${ws}/github`));
  const status = query.data;
  const app = useQuery(adminQueries.githubApp(ws)).data;
  // The rules are the workspace's, whichever way GitHub reaches it.
  const teams = status?.connected ? status.teams : (app?.teams ?? []);

  return (
    <SettingsPage
      crumbs={[t("settings.connections")]}
      title={t("settings.github")}
      description={t("integrations.github.description")}
    >
      {query.error && (
        <p role="alert" className="text-danger">
          {errorMessage(query.error)}
        </p>
      )}
      {returned?.connected && (
        <p role="status" className="text-fg-secondary">
          {t("integrations.github.connected", { name: returned.connected })}
        </p>
      )}
      {returned?.problem && (
        <p role="alert" className="text-danger">
          {returned.problem}
        </p>
      )}
      <GithubAppSection />
      {teams.length > 0 && (
        <Section
          title={t("integrations.teams")}
          description={t("integrations.github.teams.description")}
          actions={
            <Link
              to="/$slug/settings/agents"
              params={{ slug }}
              className="text-xs text-fg-tertiary underline underline-offset-2 hover:text-fg"
            >
              {t("integrations.github.throughAgents")}
            </Link>
          }
        >
          <List empty={t("integrations.noTeams")}>
            {teams.map((team) => (
              <TeamRule key={team.id} team={team} />
            ))}
          </List>
        </Section>
      )}
      {status && !status.configured && (
        <p className="text-fg-tertiary">{t("integrations.github.noSecretKey")}</p>
      )}
      {status?.configured && !status.connected && (
        <Section
          title={t("integrations.github.repositoryWebhook")}
          description={t("integrations.github.repositoryWebhook.description")}
        >
          <div>
            <Button
              variant="outline"
              disabled={connect.isPending}
              onClick={() => connect.mutate(undefined, { onSuccess: (c) => setSecret(c.secret) })}
            >
              {t("integrations.github.addWebhook")}
            </Button>
          </div>
        </Section>
      )}
      {status?.connected && (
        <>
          <Section
            title={t("integrations.github.webhook")}
            description={t("integrations.github.webhook.description")}
          >
            <CopyBlock
              label={t("integrations.github.webhook.address")}
              value={status.webhook_url ?? ""}
            />
            {secret && <CopyBlock label={t("integrations.github.secret")} value={secret} />}
            {status.local_only && (
              <p className="text-xs text-warn">{t("integrations.github.localOnly")}</p>
            )}
            <List empty="">
              {[
                <Setting
                  key="last"
                  title={t("integrations.github.lastDelivery")}
                  description={status.last_delivery ?? t("integrations.github.nothingReceived")}
                >
                  <span className="text-xs text-fg-tertiary">
                    {status.last_delivery_at ? ago(status.last_delivery_at) : ""}
                  </span>
                </Setting>,
                <Setting
                  key="secret"
                  title={t("integrations.github.secret")}
                  description={t("integrations.github.secret.description")}
                >
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      rotate.mutate(undefined, { onSuccess: (r) => setSecret(r.secret) })
                    }
                  >
                    {t("integrations.github.newSecret")}
                  </Button>
                </Setting>,
              ]}
            </List>
          </Section>
          <div>
            <ConfirmButton
              title={t("integrations.github.remove.title")}
              description={t("integrations.github.remove.description")}
              confirm={t("common.remove")}
              onConfirm={() => disconnect.mutate(undefined)}
              trigger={(open) => (
                <Button variant="destructive" onClick={open}>
                  {t("integrations.github.remove")}
                </Button>
              )}
            />
          </div>
        </>
      )}
    </SettingsPage>
  );
}

/** One team's rule: whether code connections (GitHub, GitLab) may move it, and where to. */
export function TeamRule({ team }: { team: Team }) {
  const { id: ws } = useWorkspace();
  const change = useAdminAction(ws, (body: object) =>
    done("PUT", `/workspaces/${ws}/github/teams/${team.id}`, { enabled: team.enabled, ...body }),
  );
  return (
    <Row>
      <span className="mr-auto font-medium text-fg">{team.name}</span>
      <Switch
        aria-label={t("integrations.github.switch", { team: team.name })}
        checked={team.enabled}
        onCheckedChange={(enabled) => change.mutate({ enabled })}
      />
      {team.enabled && (
        <div className="flex w-full flex-wrap gap-x-4 gap-y-2 pb-1">
          {MOVES.map((move) => (
            // biome-ignore lint/a11y/noLabelWithoutControl: the Select inside is the control
            <label key={move.field} className="flex items-center gap-1.5 text-xs text-fg-tertiary">
              {move.label}
              <Select
                value={team[move.field] ?? ""}
                onChange={(e) => change.mutate({ [move.field]: e.target.value || null })}
              >
                <option value="">{t("integrations.github.leave")}</option>
                {team.states
                  .filter((s) => s.kind !== 4)
                  .map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.name}
                    </option>
                  ))}
              </Select>
            </label>
          ))}
        </div>
      )}
    </Row>
  );
}
