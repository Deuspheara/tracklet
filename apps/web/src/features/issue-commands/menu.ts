/**
 * The order and groups of an issue's menus. The page's "…" menu keeps the desktop's flat list; the
 * right-click menu is shorter, with levels. The command menu lists the same commands in its own
 * order, which is that of `commands.ts`.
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

export type Folder = "change" | "plan" | "link" | "follow" | "copy";

const CONTEXT: (string | { folder: Folder; ids: string[] })[][] = [
  ["open", "assign-me"],
  [
    {
      folder: "change",
      ids: ["status", "priority", "assignee", "delegate", "labels", "estimate", "due"],
    },
    { folder: "plan", ids: ["project", "cycle", "milestone", "team", "repeat", "reminder"] },
    { folder: "link", ids: ["parent", "remove-parent", "sub-issue", "relation"] },
    { folder: "follow", ids: ["favorite", "subscribe", "unsubscribe"] },
    // The ways to copy are added by `contextGroups`: there is one command per field.
    { folder: "copy", ids: ["export"] },
  ],
  ["duplicate", "archive", "delete"],
];

export type ContextEntry = IssueCommand | { folder: Folder; commands: IssueCommand[] };

/** The right-click menu: what there is, in its groups; empty folders and groups are left out. */
export function contextGroups(commands: IssueCommand[]): ContextEntry[][] {
  const named = (ids: string[]) => ids.flatMap((id) => commands.find((c) => c.id === id) ?? []);
  return CONTEXT.map((group) =>
    group.flatMap((entry): ContextEntry[] => {
      if (typeof entry === "string") return named([entry]);
      const own = named(entry.ids);
      const inside = entry.folder === "copy" ? [...copyCommands(commands), ...own] : own;
      return inside.length > 0 ? [{ folder: entry.folder, commands: inside }] : [];
    }),
  ).filter((group) => group.length > 0);
}
