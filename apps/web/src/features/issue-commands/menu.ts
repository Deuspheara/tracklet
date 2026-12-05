/**
 * The right-click menu's order and groups, the desktop's. The command menu lists the same
 * commands in its own order, which is that of `commands.ts`.
 */
import type { IssueCommand } from "./commands";

const GROUPS: string[][] = [
  [
    "status",
    "assignee",
    "assign-me",
    "delegate",
    "priority",
    "labels",
    "due",
    "repeat",
    "reminder",
    "estimate",
    "project",
    "milestone",
    "cycle",
    "parent",
    "remove-parent",
    "sub-issue",
    "relation",
  ],
  ["duplicate", "favorite", "subscribe", "unsubscribe", "team", "copy-link", "open"],
  ["archive", "export", "delete"],
];

/** The commands a menu shows, in its groups; empty groups are left out. */
export const menuGroups = (commands: IssueCommand[]) =>
  GROUPS.map((ids) => ids.flatMap((id) => commands.find((c) => c.id === id) ?? [])).filter(
    (group) => group.length > 0,
  );

export const copyCommands = (commands: IssueCommand[]) =>
  commands.filter((c) => c.id.startsWith("copy-"));
