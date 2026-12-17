/** The admin's rules: whether agents act, who reaches pull requests, and the limits. */

import { useState } from "react";
import { z } from "zod";
import { core } from "@/api/core";
import { errorMessage } from "@/api/errors";
import { EditableText, Select } from "@/components/tracklet/form";
import { List, Section, Setting } from "@/components/tracklet/page";
import { Button } from "@/components/ui/button";
import { Switch } from "@/components/ui/switch";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { type agents, pullAccess, useAdminAction } from "../admin-api";
import { explain, type Group, LIMITS, type Limit, read, typed } from "./limits";

type Settings = z.infer<typeof agents>["settings"];

const saved = z.object({ saved: z.boolean() });

/** What a save changes; the rest stays. */
interface Change {
  enabled?: boolean;
  confirm_writes?: boolean;
  pull_request_access?: z.infer<typeof pullAccess>;
  link_without_approval?: boolean;
  allowed_domains?: string[];
  limits?: Record<string, number | null>;
}

function useSave(settings: Settings) {
  const { id: ws } = useWorkspace();
  const { enabled, confirm_writes } = settings;
  return useAdminAction(ws, (change: Change) =>
    core("PUT", `/workspaces/${ws}/ai/settings`, saved, { enabled, confirm_writes, ...change }),
  );
}

function Problem({ of }: { of: string | null }) {
  return of ? (
    <p role="alert" className="text-xs text-danger">
      {of}
    </p>
  ) : null;
}

export function Rules({ settings }: { settings: Settings }) {
  const save = useSave(settings);
  return (
    <>
      <Section
        title={t("agentSettings.rules.title")}
        description={t("agentSettings.rules.description")}
      >
        <Problem of={save.error ? errorMessage(save.error) : null} />
        <List empty="">
          {[
            <Setting
              key="on"
              title={t("agentSettings.rules.mayAct")}
              description={
                settings.enabled
                  ? t("agentSettings.rules.mayAct.on")
                  : t("agentSettings.rules.mayAct.description")
              }
            >
              <Switch
                aria-label={t("agentSettings.rules.mayAct")}
                checked={settings.enabled}
                onCheckedChange={(enabled) => save.mutate({ enabled })}
              />
            </Setting>,
            <Setting
              key="confirm"
              title={t("agentSettings.rules.confirm")}
              description={t("agentSettings.rules.confirm.description")}
            >
              <Switch
                aria-label={t("agentSettings.rules.confirm")}
                checked={settings.confirm_writes}
                onCheckedChange={(confirm_writes) => save.mutate({ confirm_writes })}
              />
            </Setting>,
            ...(settings.link_without_approval === undefined
              ? []
              : [
                  <Setting
                    key="unasked"
                    title={t("agentSettings.rules.link")}
                    description={
                      settings.confirm_writes
                        ? t("agentSettings.rules.link.noEffect")
                        : t("agentSettings.rules.link.description")
                    }
                  >
                    <Switch
                      aria-label={t("agentSettings.rules.link")}
                      checked={settings.link_without_approval}
                      disabled={settings.confirm_writes}
                      onCheckedChange={(link_without_approval) =>
                        save.mutate({ link_without_approval })
                      }
                    />
                  </Setting>,
                ]),
            ...(settings.allowed_domains === undefined
              ? []
              : [
                  <Setting
                    key="domains"
                    title={t("agentSettings.rules.domains")}
                    description={t("agentSettings.rules.domains.description")}
                  >
                    <EditableText
                      aria-label={t("agentSettings.rules.domains")}
                      className="w-64 text-right"
                      placeholder="docs.example.com, wiki.example.com"
                      required={false}
                      value={settings.allowed_domains.join(", ")}
                      onSave={(text) =>
                        save.mutate({ allowed_domains: text.split(/[\s,]+/).filter(Boolean) })
                      }
                    />
                  </Setting>,
                ]),
            <Setting
              key="pulls"
              title={t("agentSettings.rules.pulls")}
              description={t("agentSettings.rules.pulls.description")}
            >
              <Select
                aria-label={t("agentSettings.rules.pulls")}
                value={settings.pull_request_access}
                onChange={(e) =>
                  save.mutate({ pull_request_access: pullAccess.parse(e.target.value) })
                }
              >
                <option value="github_teams">{t("agentSettings.rules.pulls.githubTeams")}</option>
                <option value="members">{t("agentSettings.rules.pulls.members")}</option>
                <option value="admins">{t("agentSettings.rules.pulls.admins")}</option>
              </Select>
            </Setting>,
          ]}
        </List>
      </Section>
      <Limits
        settings={settings}
        group="run"
        title={t("agentSettings.rules.runLimits")}
        description={t("agentSettings.rules.runLimits.description")}
      />
      <Limits
        settings={settings}
        group="approval"
        title={t("agentSettings.rules.withoutApproval")}
        description={
          settings.link_without_approval
            ? t("agentSettings.rules.withoutApproval.linking")
            : t("agentSettings.rules.withoutApproval.description")
        }
      />
    </>
  );
}

function Limits({
  settings,
  group,
  title,
  description,
}: {
  settings: Settings;
  group: Group;
  title: string;
  description: string;
}) {
  const save = useSave(settings);
  /** What was typed and cannot be saved. */
  const [wrong, setWrong] = useState<string | null>(null);
  const rows = LIMITS.filter((kind) => kind.group === group).flatMap((kind) => {
    const limit = settings.limits.find((l: Limit) => l.key === kind.key);
    if (!limit) return [];
    const set = (value: number | null) => save.mutate({ limits: { [kind.key]: value } });
    return [
      <Setting key={kind.key} title={kind.title} description={explain(kind, limit)}>
        <div className="flex items-center gap-2">
          {limit.own !== null && (
            <Button
              variant="ghost"
              size="sm"
              aria-label={t("agentSettings.rules.resetLabel", { title: kind.title })}
              onClick={() => {
                setWrong(null);
                set(null);
              }}
            >
              {t("agentSettings.rules.reset")}
            </Button>
          )}
          <EditableText
            aria-label={kind.title}
            inputMode="numeric"
            className="w-28 text-right tabular-nums"
            required={false}
            value={typed(limit.value)}
            onSave={(text) => {
              // Emptied: the default again.
              const next = text ? read(kind, limit, text) : { value: null };
              if ("wrong" in next) return setWrong(next.wrong);
              setWrong(null);
              set(next.value);
            }}
          />
          {kind.credits && (
            <span className="text-fg-tertiary text-xs">{t("agentSettings.creditsUnit")}</span>
          )}
        </div>
      </Setting>,
    ];
  });
  if (!rows.length) return null;
  return (
    <Section title={title} description={description}>
      <Problem of={wrong ?? (save.error ? errorMessage(save.error) : null)} />
      <List empty="">{rows}</List>
    </Section>
  );
}
