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
    Assignee: id ? lookups.users.get(id)?.name : "No assignee",
    Project: id ? lookups.projects.get(id)?.name : "No project",
    Label: id ? lookups.labels.get(id)?.name : "No label",
    Cycle: id ? lookups.cycles.get(id)?.name : "No cycle",
    Team: id ? lookups.teams.get(id)?.name : "No team",
  };
  return {
    key,
    name: state?.name ?? names[by] ?? (id ? "" : "None"),
    value: id,
    kind: state?.kind,
    color: state?.color,
    state_ids: state ? [state.id] : [],
    count: 0,
    parts: [],
  };
}
