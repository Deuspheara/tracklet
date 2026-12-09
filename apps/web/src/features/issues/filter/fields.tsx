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
import { PRIORITIES } from "@/lib/priority";
import type { FieldKey, Op, Value } from "./model";

export const FIELDS: Record<FieldKey, { label: string; icon: LucideIcon }> = {
  status: { label: "Status", icon: Target },
  assignee: { label: "Assignee", icon: CircleUserRound },
  creator: { label: "Creator", icon: CircleUserRound },
  priority: { label: "Priority", icon: SignalHigh },
  label: { label: "Labels", icon: Tag },
  project: { label: "Project", icon: Box },
  cycle: { label: "Cycle", icon: RefreshCw },
  due: { label: "Due date", icon: CalendarDays },
  time_in_status: { label: "Time in status", icon: Clock },
  triage: { label: "Triage", icon: Inbox },
  estimate: { label: "Estimate", icon: Target },
  milestone: { label: "Milestone", icon: Diamond },
  delegate: { label: "Delegate", icon: Bot },
  subscriber: { label: "Subscriber", icon: Bell },
  relation: { label: "Relations", icon: Link2 },
  links: { label: "Links", icon: Paperclip },
  created: { label: "Created date", icon: CalendarDays },
  completed: { label: "Completed date", icon: CalendarDays },
  title: { label: "Content", icon: FileText },
  team: { label: "Team", icon: Users },
};

/** In the order the menu lists them; a team is only ever set by clicking a chart. */
export const OFFERED = (Object.keys(FIELDS) as FieldKey[]).filter((f) => f !== "team");

export const opsOf = (field: FieldKey): Op[] =>
  field === "label" ? ["any", "all", "none"] : ["is", "is_not"];

/** The operator as a chip words it; plural when there are several values. */
export function opLabel(field: FieldKey, op: Op, many: boolean): string {
  const is = op === "is";
  if (field === "created" || field === "completed") return is ? "after" : "before";
  if (field === "time_in_status") return is ? "is over" : "is under";
  if (field === "title") return is ? "contains" : "does not contain";
  if (op === "is") return many ? "is any of" : "is";
  if (op === "is_not") return many ? "is none of" : "is not";
  if (op === "any") return many ? "include any of" : "include";
  return op === "all" ? "include all of" : "do not include";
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
  pairs.map(([t, label]) => ({ value: { t }, label }));

const DATES = words([
  ["1d", "1 day ago"],
  ["1w", "1 week ago"],
  ["1m", "1 month ago"],
  ["3m", "3 months ago"],
  ["1y", "1 year ago"],
]);

const STATUS_KINDS = ["Backlog", "Todo", "In Progress", "Done", "Canceled"];

const none = (label: string): Choice => ({ value: "none", label });

export function choicesOf(field: FieldKey, { directory, teamId, milestones }: Source): Choice[] {
  const people: Choice[] = [
    { value: "me", label: "Me" },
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
      return [none("No assignee"), ...people];
    case "delegate":
      return [none("Not delegated"), ...people];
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
        none("No label"),
        ...ofTeam(directory.labels).map((l) => ({
          value: l.id,
          label: l.name,
          icon: <Dot color={l.color} />,
        })),
      ];
    case "project":
      return [
        none("No project"),
        ...directory.projects.map((p) => ({
          value: p.id,
          label: p.name,
          icon: <ProjectIcon project={p} size={14} />,
        })),
      ];
    case "cycle":
      return [
        none("No cycle"),
        ...ofTeam(directory.cycles).map((c) => ({
          value: c.id,
          label: c.name || `Cycle ${c.number}`,
        })),
      ];
    case "team":
      return directory.teams.map((t) => ({ value: t.id, label: t.name }));
    case "milestone":
      return [none("No milestone"), ...milestones.map((m) => ({ value: m.id, label: m.name }))];
    case "estimate":
      return [
        none("No estimate"),
        ...[1, 2, 3, 4, 5, 8, 13].map((n) => ({ value: n, label: String(n) })),
      ];
    case "time_in_status":
      return [1, 3, 7, 14, 30].map((n) => ({ value: n, label: n === 1 ? "1 day" : `${n} days` }));
    case "due":
      return words([
        ["overdue", "Overdue"],
        ["today", "Today"],
        ["week", "Next 7 days"],
        ["none", "No due date"],
      ]);
    case "triage":
      return words([["triage", "In triage"]]);
    case "relation":
      return words([
        ["blocked", "Blocked"],
        ["blocking", "Blocking"],
        ["related", "Has related issues"],
        ["duplicate", "Duplicate"],
        ["parent", "Has sub-issues"],
        ["sub", "Is a sub-issue"],
        ["none", "No relations"],
      ]);
    case "links":
      return words([
        ["pull_request", "Pull request"],
        ["file", "File"],
        ["none", "No links"],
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
  return typeof value === "number" ? String(value) : value === "me" ? "Me" : "Unknown";
}
