/**
 * Every rule that exists, one "when… then…" line each, with what really runs. It reads and writes
 * the same settings as the sections below: there is no second copy of a rule.
 */

import { useQuery } from "@tanstack/react-query";
import { put, useRecords, useWrite } from "@/api/records";
import { List, Row, Section } from "@/components/tracklet/page";
import { Switch } from "@/components/ui/switch";
import { adminQueries, done, useAdminAction } from "@/features/settings/admin-api";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { cadence } from "@/lib/recurrence";
import { ADMIN } from "@/lib/roles";

/** `INHERIT_CYCLES` in `crates/model`: a sub-team that takes its parent's cycle rule. */
const INHERIT_CYCLES = 8;
/** The connectors whose links move issues by the Git rules. */
const CODE_LINKS = ["github", "gitlab"];

type State = "on" | "off" | "mac" | "nobody" | "parent" | "unconnected" | "paused";
const BADGES: Record<State, { text: string; tone: string }> = {
  on: { text: t("automations.overview.on"), tone: "text-fg" },
  off: { text: t("automations.overview.off"), tone: "text-fg-tertiary" },
  mac: { text: t("automations.overview.mac"), tone: "text-fg" },
  nobody: { text: t("automations.overview.nobody"), tone: "text-warn" },
  parent: { text: t("automations.overview.parent"), tone: "text-fg-tertiary" },
  unconnected: { text: t("automations.overview.unconnected"), tone: "text-warn" },
  paused: { text: t("automations.overview.paused"), tone: "text-warn" },
};

interface Line {
  key: string;
  title: string;
  detail?: string | undefined;
  state: State;
  /** Only where the setting already has an "off". */
  toggle?: { checked: boolean; change: (on: boolean) => void } | undefined;
}

const after = (days: number) =>
  days > 0 ? t("admin.workflow.afterDays", { count: days }) : undefined;

export function Overview({ teamId }: { teamId: string }) {
  const { directory } = useWorkspace();
  const admin = directory.me.role >= ADMIN;
  const by = { field: "team_id", value: teamId } as const;
  const automations = useRecords("team_automation", by);
  const rules = useRecords("cycle_rule", by);
  const autoAdds = useRecords("cycle_auto_add", by);
  const triages = useRecords("team_triage", by);
  const recurring = useRecords("recurring_issue", by);
  const profile = useRecords("team_profile", by);
  const memberships = useRecords("membership");
  const inherits = ((profile.data?.[0]?.inherits ?? 0) & INHERIT_CYCLES) !== 0;
  const parent = inherits ? (profile.data?.[0]?.parent_id ?? undefined) : undefined;
  const parentRules = useRecords(
    "cycle_rule",
    { field: "team_id", value: parent ?? "" },
    { enabled: !!parent },
  );
  const { send } = useWrite();
  const git = useGitLine(teamId, admin);
  const webhooks = useWebhookLines(admin);

  const reads = [automations, rules, autoAdds, triages, recurring, profile, memberships];
  // No line is shown before what it says has been read.
  const ready = reads.every((read) => read.isSuccess) && (!parent || parentRules.isSuccess);

  const automation = automations.data?.[0];
  const rule = rules.data?.[0];
  const applied = inherits ? parentRules.data?.[0] : rule;
  const joining = {
    started: autoAdds.data?.[0]?.started ?? false,
    completed: autoAdds.data?.[0]?.completed ?? false,
  };
  const triage = {
    enabled: triages.data?.[0]?.enabled ?? false,
    require_priority: triages.data?.[0]?.require_priority ?? false,
  };

  // The job runs on the Mac of an admin who is in the team, and in its parent for inherited cycles.
  const member = (user: string, team: string) =>
    memberships.data?.some((m) => m.user_id === user && m.team_id === team);
  const someMac = memberships.data?.some(
    (m) =>
      m.team_id === null &&
      m.role >= ADMIN &&
      member(m.user_id, teamId) &&
      (!parent || member(m.user_id, parent)),
  );
  const byMac = (on: boolean): State => (on ? (someMac ? "mac" : "nobody") : "off");

  const simple = (on: boolean): State => (on ? "on" : "off");
  const join = (which: keyof typeof joining, title: string): Line => ({
    key: which,
    title,
    state: simple(joining[which]),
    toggle: admin
      ? {
          checked: joining[which],
          change: (on) => send(put("cycle_auto_add", { team_id: teamId, ...joining, [which]: on })),
        }
      : undefined,
  });
  const creating = !!rule && rule.cadence_weeks > 0 && rule.auto_start;
  const moving = applied?.rollover ?? false;

  const lines: Line[] = [
    {
      key: "close",
      title: t("automations.close"),
      detail: after(automation?.close_after_days ?? 0),
      state: simple((automation?.close_after_days ?? 0) > 0),
    },
    {
      key: "archive",
      title: t("automations.archive"),
      detail: after(automation?.archive_after_days ?? 0),
      state: simple((automation?.archive_after_days ?? 0) > 0),
    },
    {
      key: "cycles",
      title: t("automations.createCycles"),
      detail: creating ? t("admin.workflow.everyWeeks", { count: rule.cadence_weeks }) : undefined,
      state: inherits ? "parent" : byMac(creating),
    },
    {
      key: "rollover",
      title: t("automations.rollover"),
      // The parent's rule is only readable by its members: unseen is not "off".
      state: inherits && !parentRules.data?.length ? "parent" : byMac(moving),
      toggle:
        admin && !inherits
          ? {
              checked: moving,
              change: (rollover) =>
                send(
                  put("cycle_rule", {
                    team_id: teamId,
                    cadence_weeks: rule?.cadence_weeks ?? 0,
                    auto_start: rule?.auto_start ?? false,
                    cooldown_days: rule?.cooldown_days ?? 0,
                    rollover,
                  }),
                ),
            }
          : undefined,
    },
    join("started", t("automations.addStarted")),
    join("completed", t("automations.addCompleted")),
    {
      key: "triage",
      title: t("automations.overview.triage"),
      state: simple(triage.enabled),
      toggle: admin
        ? {
            checked: triage.enabled,
            change: (enabled) => send(put("team_triage", { team_id: teamId, ...triage, enabled })),
          }
        : undefined,
    },
    ...(recurring.data ?? []).map(
      (each): Line => ({
        key: each.id,
        title: t("automations.overview.recurring", { title: each.title }),
        detail: cadence(each.unit, each.every),
        state: "on",
      }),
    ),
    ...git,
    ...webhooks,
  ];

  return (
    <Section title={t("automations.overview")} description={t("automations.overview.description")}>
      <List empty={t("common.loading")}>
        {(ready ? lines : []).map((line) => (
          <Row key={line.key}>
            <div className="min-w-0 flex-1 basis-56">
              <p className="break-words text-fg">{line.title}</p>
              {line.detail && <p className="text-xs text-fg-tertiary">{line.detail}</p>}
            </div>
            <div className="ml-auto flex items-center gap-3">
              <span
                className={`rounded-full border border-strong px-2 py-0.5 text-xs ${BADGES[line.state].tone}`}
              >
                {BADGES[line.state].text}
              </span>
              {/* The empty box keeps the badges in one column. */}
              <span className="flex w-8 justify-end">
                {line.toggle && (
                  <Switch
                    aria-label={t("automations.overview.switch", { rule: line.title })}
                    checked={line.toggle.checked}
                    onCheckedChange={line.toggle.change}
                  />
                )}
              </span>
            </div>
          </Row>
        ))}
      </List>
    </Section>
  );
}

/** The team's Git rule, which only an admin can read. */
function useGitLine(teamId: string, admin: boolean): Line[] {
  const { id: ws } = useWorkspace();
  const hook = useQuery({ ...adminQueries.github(ws), enabled: admin });
  const app = useQuery({ ...adminQueries.githubApp(ws), enabled: admin });
  const connectors = useQuery({ ...adminQueries.connectors(ws), enabled: admin });
  const change = useAdminAction(ws, (enabled: boolean) =>
    done("PUT", `/workspaces/${ws}/github/teams/${teamId}`, { enabled }),
  );
  const counts = connectors.data?.connectors ?? [];
  // Teams and their rules come with whichever of them has a connection.
  const gitlab = useQuery({
    ...adminQueries.connection(ws, "gitlab"),
    enabled: admin && counts.some((c) => c.connector.id === "gitlab" && c.connections > 0),
  });
  if (!hook.data || !app.data || !connectors.data) return [];
  const teams = hook.data.connected
    ? hook.data.teams
    : app.data.teams.length > 0
      ? app.data.teams
      : (gitlab.data?.teams ?? []);
  const team = teams.find((each) => each.id === teamId);
  if (!team) return [];
  const connected =
    hook.data.connected ||
    app.data.connections.some((each) => !each.revoked) ||
    counts.some((c) => CODE_LINKS.includes(c.connector.id) && c.connections > c.revoked);
  const moves = team.enabled && !!(team.on_start || team.on_review || team.on_merge);
  return [
    {
      key: "git",
      title: t("automations.overview.git"),
      state: moves ? (connected ? "on" : "unconnected") : "off",
      toggle: { checked: team.enabled, change: (on) => change.mutate(on) },
    },
  ];
}

/** The workspace's outgoing webhooks: rules of no single team. */
function useWebhookLines(admin: boolean): Line[] {
  const { id: ws } = useWorkspace();
  const query = useQuery({ ...adminQueries.webhooks(ws), enabled: admin });
  const change = useAdminAction(ws, ({ id, enabled }: { id: string; enabled: boolean }) =>
    done("PUT", `/workspaces/${ws}/webhooks/${id}`, { enabled }),
  );
  return (query.data?.webhooks ?? []).map((hook) => ({
    key: hook.id,
    title: t("automations.overview.webhook", { host: new URL(hook.url).host }),
    detail: t("automations.overview.everyTeam"),
    state: !hook.enabled ? "off" : hook.creator_is_admin ? "on" : "paused",
    toggle: { checked: hook.enabled, change: (enabled) => change.mutate({ id: hook.id, enabled }) },
  }));
}
