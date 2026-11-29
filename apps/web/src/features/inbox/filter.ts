/** Which notifications the list shows, by the desktop's five properties. Pure. */
import type { InboxItem } from "@/api/generated";

export const DIMENSIONS = {
  kind: "Notification type",
  project: "Project",
  priority: "Issue priority",
  status: "Issue status type",
  from: "From",
} as const;
export type Dimension = keyof typeof DIMENSIONS;

/** One value per property: `people`, `agents` or a person's id for who it is from. */
export type InboxFilter = Partial<Record<Dimension, string>>;

export const NONE = "none";
export const PEOPLE = "people";
export const AGENTS = "agents";

export function admits(
  item: InboxItem,
  filter: InboxFilter,
  /** The kind of the status the item's issue is in. */
  statusKind: (item: InboxItem) => number | undefined,
): boolean {
  const { kind, project, priority, status, from } = filter;
  return (
    (kind === undefined || String(item.kind) === kind) &&
    (project === undefined || (item.project_id ?? NONE) === project) &&
    (priority === undefined || String(item.priority ?? "") === priority) &&
    (status === undefined || String(statusKind(item) ?? "") === status) &&
    (from === undefined ||
      (from === PEOPLE && !item.from_agent) ||
      (from === AGENTS && item.from_agent) ||
      item.actor_id === from)
  );
}

/** Choosing the value in force clears its property. */
export function picked(filter: InboxFilter, dimension: Dimension, value: string): InboxFilter {
  const next = { ...filter };
  if (next[dimension] === value) delete next[dimension];
  else next[dimension] = value;
  return next;
}

/** When a notification may be put off to, as the desktop's menu offers. */
export function snoozeChoices(now: number) {
  const hour = 3_600_000;
  return (
    [
      ["Later today", 3],
      ["Tomorrow", 24],
      ["This weekend", 4 * 24],
      ["Next week", 7 * 24],
    ] as const
  ).map(([label, hours]) => ({ label, at: now + hours * hour }));
}
