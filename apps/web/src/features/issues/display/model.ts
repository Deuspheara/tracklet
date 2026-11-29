/**
 * How a list or board is laid out, in the JSON saved views and team defaults store (the
 * desktop's `DisplayOpts`). Pure.
 */
import { z } from "zod";

export const GROUPINGS = [
  "Status",
  "Assignee",
  "Project",
  "Priority",
  "Cycle",
  "Label",
  "Parent",
  "Team",
  "Milestone",
  "None",
] as const;
export type Grouping = (typeof GROUPINGS)[number];

export const ORDERINGS = [
  "Priority",
  "Updated",
  "TimeInStatus",
  "Created",
  "Due",
  "Title",
  "Manual",
] as const;
export type Ordering = (typeof ORDERINGS)[number];

export const COMPLETED = ["All", "Week", "Month", "None"] as const;

export const GROUPING_NAMES: Record<Grouping, string> = {
  Status: "Status",
  Assignee: "Assignee",
  Project: "Project",
  Priority: "Priority",
  Cycle: "Cycle",
  Label: "Label",
  Parent: "Parent issue",
  Team: "Team",
  Milestone: "Milestone",
  None: "No grouping",
};

export const ORDERING_NAMES: Record<Ordering, string> = {
  Priority: "Priority",
  Updated: "Updated",
  TimeInStatus: "Time in status",
  Created: "Created",
  Due: "Due date",
  Title: "Title",
  Manual: "Manual",
};

export const COMPLETED_NAMES: Record<(typeof COMPLETED)[number], string> = {
  All: "All",
  Week: "Past week",
  Month: "Past month",
  None: "None",
};

const shown = (on: boolean) => z.boolean().catch(on);

const props = z.object({
  priority: shown(true),
  id: shown(true),
  status: shown(true),
  labels: shown(true),
  project: shown(true),
  milestone: shown(false),
  due: shown(true),
  created: shown(true),
  updated: shown(false),
  links: shown(false),
  assignee: shown(true),
  time_in_status: shown(false),
});
export type Props = z.infer<typeof props>;

/** The properties offered: those a list or a board draws. */
export const PROP_NAMES: [keyof Props, string][] = [
  ["priority", "Priority"],
  ["id", "ID"],
  ["status", "Status"],
  ["labels", "Labels"],
  ["project", "Project"],
  ["milestone", "Milestone"],
  ["due", "Due date"],
  ["created", "Created"],
  ["updated", "Updated"],
  ["assignee", "Assignee"],
  ["time_in_status", "Time in status"],
];

export const displaySchema = z.object({
  grouping: z.enum(GROUPINGS).catch("Status"),
  ordering: z.enum(ORDERINGS).catch("Priority"),
  descending: z.boolean().catch(false),
  completed_recency: z.boolean().catch(false),
  completed: z.enum(COMPLETED).catch("All"),
  show_sub_issues: z.boolean().catch(true),
  show_empty_groups: z.boolean().catch(false),
  props: props.catch(() => props.parse({})),
  board: z.boolean().catch(false),
  sub_grouping: z.enum(GROUPINGS).catch("None"),
  nested: z.boolean().catch(false),
});
export type Display = z.infer<typeof displaySchema>;

export const defaultDisplay = (): Display => displaySchema.parse({});

/** The stored form, read: `null` when it is not display options at all. */
export function parseDisplay(json: string | null | undefined): Display | null {
  try {
    const read = displaySchema.safeParse(JSON.parse(json ?? "null"));
    return read.success ? read.data : null;
  } catch {
    return null;
  }
}

/** The second level of headings, which repeating the first would not add. */
export const partsOf = (display: Display): Grouping =>
  display.sub_grouping === display.grouping ? "None" : display.sub_grouping;

/** What the server needs of it: everything but which properties are drawn. */
export function serverDisplay({ props: _, board: __, ...display }: Display): string {
  return JSON.stringify(display);
}

/** Ungrouped, last changed first: how search results come. */
export const RECENT_FIRST = JSON.stringify({ grouping: "None", ordering: "Updated" });
