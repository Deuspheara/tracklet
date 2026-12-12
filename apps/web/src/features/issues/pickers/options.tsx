/** The choices of each property, from the directory. */

import { CircleDashed, RefreshCw } from "lucide-react";
import type { Directory, DirectoryTeam } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { Dot } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { labelsFor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import { isMember } from "@/lib/roles";
import type { Option } from "./picker";

/** The choice that clears a property. */
export const NONE = "none";

export const statusOptions = (team: DirectoryTeam): Option[] =>
  team.states.map((s) => ({ id: s.id, label: s.name, icon: <StatusIcon kind={s.kind} /> }));

/** "No priority" first, then urgent to low, as the desktop lists them. */
export const priorityOptions: Option[] = PRIORITIES.map((label, value) => ({
  id: String(value),
  label,
  icon: <PriorityIcon priority={value} />,
}));

const person = (u: Directory["users"][number]): Option => ({
  id: u.id,
  label: u.name,
  icon: <Avatar name={u.name} agent={u.is_agent} size={16} />,
});

/** An issue is assigned to a person; an agent is its delegate, as on the desktop. */
export const assigneeOptions = (directory: Directory): Option[] => [
  { id: NONE, label: t("pick.noAssignee"), icon: <NoAvatar size={16} /> },
  ...directory.users.filter((u) => !u.is_agent && isMember(u)).map(person),
];

/**
 * Every agent, including one that belongs to a team only. Empty when there is none: there is
 * nothing to offer then.
 */
export const delegateOptions = (directory: Directory): Option[] => {
  const agents = directory.users.filter((u) => u.is_agent && isMember(u)).map(person);
  if (agents.length === 0) return [];
  return [{ id: NONE, label: t("pick.noAgent"), icon: <NoAvatar size={16} /> }, ...agents];
};

export const labelOptions = (directory: Directory, teamId: string): Option[] =>
  labelsFor(directory, teamId).map((l) => ({
    id: l.id,
    label: l.name,
    icon: <Dot color={l.color} />,
  }));

/** Labels of the whole workspace: those projects and initiatives carry. */
export const workspaceLabelOptions = (directory: Directory): Option[] =>
  directory.labels
    .filter((l) => !l.team_id)
    .map((l) => ({ id: l.id, label: l.name, icon: <Dot color={l.color} /> }));

/** The kinds a status may be of. */
export const statusKindOptions: Option[] = [
  t("status.backlog"),
  t("kind.todo"),
  t("kind.inProgress"),
  t("kind.done"),
  t("status.canceled"),
].map((label, kind) => ({ id: String(kind), label, icon: <StatusIcon kind={kind} /> }));

export const projectOptions = (directory: Directory): Option[] => [
  {
    id: NONE,
    label: t("pick.noProject"),
    icon: <CircleDashed size={14} className="text-fg-tertiary" />,
  },
  ...directory.projects.map((p) => ({
    id: p.id,
    label: p.name,
    icon: <ProjectIcon project={p} size={14} />,
  })),
];

export const cycleOptions = (directory: Directory, teamId: string): Option[] => [
  {
    id: NONE,
    label: t("pick.noCycle"),
    icon: <CircleDashed size={14} className="text-fg-tertiary" />,
  },
  ...directory.cycles
    .filter((c) => c.team_id === teamId)
    .map((c) => ({
      id: c.id,
      label: c.name || t("issue.cycleNumber", { number: c.number }),
      icon: <RefreshCw size={14} className="text-fg-tertiary" />,
    })),
];

/** Add `id` to the list, or take it out. */
export const toggled = (list: string[], id: string) =>
  list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
