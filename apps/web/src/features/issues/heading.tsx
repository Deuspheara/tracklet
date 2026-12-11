/** What a heading looks like and how a new one is named. */

import { CornerLeftUp, Diamond, RefreshCw } from "lucide-react";
import type { IssueGroup, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { TeamMark } from "@/components/tracklet/logo";
import { Dot } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { type Lookups, teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import type { Grouping } from "./display/model";

export function HeadingIcon({ group }: { group: IssueGroup }) {
  const { lookups } = useWorkspace();
  const prefix = group.key.slice(0, group.key.indexOf(":"));
  const value = group.value ?? "";
  switch (prefix) {
    case "status":
      return <StatusIcon kind={group.kind ?? 1} />;
    case "priority":
      return <PriorityIcon priority={Number(value)} />;
    case "assignee": {
      const user = lookups.users.get(value);
      return user ? <Avatar name={user.name} agent={user.is_agent} size={16} /> : <NoAvatar />;
    }
    case "project":
      return <ProjectIcon project={lookups.projects.get(value)} size={14} />;
    case "label":
      return <Dot color={lookups.labels.get(value)?.color ?? "var(--t-text-quaternary)"} />;
    case "team": {
      const team = lookups.teams.get(value);
      return team ? <TeamMark name={team.name} color={teamColor(team)} size={14} /> : null;
    }
    case "cycle":
      return <RefreshCw size={14} className="text-fg-tertiary" />;
    case "milestone":
      return <Diamond size={14} className="text-fg-tertiary" />;
    default:
      return <CornerLeftUp size={14} className="text-fg-tertiary" />;
  }
}

/**
 * How a heading reads. The server words "none" and priority headings in English, so those are
 * named here from the key; the others are the workspace's own names.
 */
export function groupName(group: IssueGroup): string {
  const [prefix = "", value] = group.key.split(":");
  if (prefix === "priority") return PRIORITIES[Number(value)] ?? group.name;
  return value === "none" ? (NONE[prefix] ?? group.name) : group.name;
}

const NONE: Record<string, string> = {
  assignee: t("pick.noAssignee"),
  project: t("pick.noProject"),
  label: t("filter.noLabel"),
  cycle: t("pick.noCycle"),
  team: t("group.noTeam"),
  milestone: t("issue.noMilestone"),
  parent: t("group.noParent"),
};

/**
 * The heading an issue moved under before the server has sent it, named from what is at hand;
 * the next answer replaces it.
 */
export function newHeading(
  lookups: Lookups,
  by: Grouping,
  key: string,
  issue: IssueSummary,
): IssueGroup {
  const state = by === "Status" ? lookups.states.get(issue.state_id) : undefined;
  const value = by === "Status" ? null : key.slice(key.indexOf(":") + 1);
  const id = value === "none" ? null : value;
  const names: Partial<Record<Grouping, string | undefined>> = {
    Priority: PRIORITIES[issue.priority],
    Assignee: id ? lookups.users.get(id)?.name : t("pick.noAssignee"),
    Project: id ? lookups.projects.get(id)?.name : t("pick.noProject"),
    Label: id ? lookups.labels.get(id)?.name : t("filter.noLabel"),
    Cycle: id ? lookups.cycles.get(id)?.name : t("pick.noCycle"),
    Team: id ? lookups.teams.get(id)?.name : t("group.noTeam"),
  };
  return {
    key,
    name: state?.name ?? names[by] ?? (id ? "" : t("display.none")),
    value: id,
    kind: state?.kind,
    color: state?.color,
    state_ids: state ? [state.id] : [],
    count: 0,
    parts: [],
  };
}
