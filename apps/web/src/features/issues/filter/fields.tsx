/** What each filter field is called, which operators it has and which values it offers. */

import {
  Bell,
  Bot,
  Box,
  CalendarDays,
  CircleUserRound,
  Clock,
  Diamond,
  FileText,
  Inbox,
  Link2,
  type LucideIcon,
  Paperclip,
  RefreshCw,
  SignalHigh,
  Tag,
  Target,
  Users,
} from "lucide-react";
import type { ReactNode } from "react";
import type { Directory } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { Dot } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import type { FieldKey, Op, Value } from "./model";

export const FIELDS: Record<FieldKey, { label: string; icon: LucideIcon }> = {
  status: { label: t("field.status"), icon: Target },
  assignee: { label: t("issue.assignee"), icon: CircleUserRound },
  creator: { label: t("filter.creator"), icon: CircleUserRound },
  priority: { label: t("field.priority"), icon: SignalHigh },
  label: { label: t("issue.labels"), icon: Tag },
  project: { label: t("projects.project"), icon: Box },
  cycle: { label: t("issue.cycle"), icon: RefreshCw },
  due: { label: t("issue.dueDate"), icon: CalendarDays },
  time_in_status: { label: t("filter.timeInStatus"), icon: Clock },
  triage: { label: t("filter.triage"), icon: Inbox },
  estimate: { label: t("issue.estimate"), icon: Target },
  milestone: { label: t("issue.milestone"), icon: Diamond },
  delegate: { label: t("issue.delegate"), icon: Bot },
  subscriber: { label: t("filter.subscriber"), icon: Bell },
  relation: { label: t("issue.relations"), icon: Link2 },
  links: { label: t("filter.links"), icon: Paperclip },
  created: { label: t("filter.createdDate"), icon: CalendarDays },
  completed: { label: t("filter.completedDate"), icon: CalendarDays },
  title: { label: t("filter.content"), icon: FileText },
  team: { label: t("projects.team"), icon: Users },
};

/** In the order the menu lists them; a team is only ever set by clicking a chart. */
export const OFFERED = (Object.keys(FIELDS) as FieldKey[]).filter((f) => f !== "team");

export const opsOf = (field: FieldKey): Op[] =>
  field === "label" ? ["any", "all", "none"] : ["is", "is_not"];

/** The operator as a chip words it; plural when there are several values. */
export function opLabel(field: FieldKey, op: Op, many: boolean): string {
  const is = op === "is";
  if (field === "created" || field === "completed") return is ? t("op.after") : t("op.before");
  if (field === "time_in_status") return is ? t("op.isOver") : t("op.isUnder");
  if (field === "title") return is ? t("op.contains") : t("op.notContains");
  if (op === "is") return many ? t("op.anyOf") : t("op.is");
  if (op === "is_not") return many ? t("op.noneOf") : t("op.isNot");
  if (op === "any") return many ? t("op.includeAny") : t("op.include");
  return op === "all" ? t("op.includeAll") : t("op.notInclude");
}

export interface Choice {
  value: Value;
  label: string;
  icon?: ReactNode;
}

/** What choices are made from. */
export interface Source {
  directory: Directory;
  /** Narrows statuses, labels and cycles to one team's. */
  teamId?: string;
  milestones: { id: string; name: string }[];
}

const words = (pairs: [string, string][]): Choice[] =>
  pairs.map(([id, label]) => ({ value: { t: id }, label }));

const DATES = words([
  ["1d", t("ago.day")],
  ["1w", t("ago.week")],
  ["1m", t("ago.month")],
  ["3m", t("ago.quarter")],
  ["1y", t("ago.year")],
]);

const STATUS_KINDS = [
  t("status.backlog"),
  t("kind.todo"),
  t("kind.inProgress"),
  t("kind.done"),
  t("status.canceled"),
];

const none = (label: string): Choice => ({ value: "none", label });

export function choicesOf(field: FieldKey, { directory, teamId, milestones }: Source): Choice[] {
  const people: Choice[] = [
    { value: "me", label: t("filter.me") },
    ...directory.users
      .filter((u) => u.id !== directory.me.user_id)
      .map((u) => ({
        value: u.id,
        label: u.name,
        icon: <Avatar name={u.name} agent={u.is_agent} size={16} />,
      })),
  ];
  const ofTeam = <T extends { team_id?: string | null }>(rows: T[]) =>
    rows.filter((r) => !teamId || !r.team_id || r.team_id === teamId);
  switch (field) {
    case "status":
      return STATUS_KINDS.map((label, kind) => ({
        value: kind,
        label,
        icon: <StatusIcon kind={kind} />,
      }));
    case "assignee":
      return [none(t("pick.noAssignee")), ...people];
    case "delegate":
      return [none(t("filter.notDelegated")), ...people];
    case "creator":
    case "subscriber":
      return people;
    case "priority":
      return PRIORITIES.map((label, value) => ({
        value,
        label,
        icon: <PriorityIcon priority={value} />,
      }));
    case "label":
      return [
        none(t("filter.noLabel")),
        ...ofTeam(directory.labels).map((l) => ({
          value: l.id,
          label: l.name,
          icon: <Dot color={l.color} />,
        })),
      ];
    case "project":
      return [
        none(t("pick.noProject")),
        ...directory.projects.map((p) => ({
          value: p.id,
          label: p.name,
          icon: <ProjectIcon project={p} size={14} />,
        })),
      ];
    case "cycle":
      return [
        none(t("pick.noCycle")),
        ...ofTeam(directory.cycles).map((c) => ({
          value: c.id,
          label: c.name || t("issue.cycleNumber", { number: c.number }),
        })),
      ];
    case "team":
      return directory.teams.map((team) => ({ value: team.id, label: team.name }));
    case "milestone":
      return [
        none(t("issue.noMilestone")),
        ...milestones.map((m) => ({ value: m.id, label: m.name })),
      ];
    case "estimate":
      return [
        none(t("pick.noEstimate")),
        ...[1, 2, 3, 4, 5, 8, 13].map((n) => ({ value: n, label: String(n) })),
      ];
    case "time_in_status":
      return [1, 3, 7, 14, 30].map((n) => ({ value: n, label: t("filter.days", { count: n }) }));
    case "due":
      return words([
        ["overdue", t("filter.overdue")],
        ["today", t("due.today")],
        ["week", t("filter.next7")],
        ["none", t("pick.noDueDate")],
      ]);
    case "triage":
      return words([["triage", t("filter.inTriage")]]);
    case "relation":
      return words([
        ["blocked", t("filter.blocked")],
        ["blocking", t("filter.blocking")],
        ["related", t("filter.hasRelated")],
        ["duplicate", t("filter.duplicate")],
        ["parent", t("filter.hasSub")],
        ["sub", t("filter.isSub")],
        ["none", t("filter.noRelations")],
      ]);
    case "links":
      return words([
        ["pull_request", t("filter.pullRequest")],
        ["file", t("filter.file")],
        ["none", t("filter.noLinks")],
      ]);
    case "created":
    case "completed":
      return DATES;
    case "title":
      return [];
  }
}

/** How a chosen value reads, also when it is no longer offered. */
export function valueLabel(value: Value, choices: Choice[]): string {
  const found = choices.find((c) => JSON.stringify(c.value) === JSON.stringify(value));
  if (found) return found.label;
  if (typeof value === "object") return value.t;
  return typeof value === "number"
    ? String(value)
    : value === "me"
      ? t("filter.me")
      : t("filter.unknown");
}
