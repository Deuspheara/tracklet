/** Which notifications the list shows, by the desktop's five properties. Pure. */

import type { InboxItem } from "@/api/generated";
import { t } from "@/i18n";

export const DIMENSIONS = {
  kind: t("inbox.dimension.kind"),
  project: t("projects.project"),
  priority: t("inbox.dimension.priority"),
  status: t("inbox.dimension.status"),
  from: t("inbox.dimension.from"),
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
  return [
    { label: t("inbox.snooze.laterToday"), at: now + 3 * hour },
    { label: t("due.tomorrow"), at: now + 24 * hour },
    { label: t("inbox.snooze.weekend"), at: comingSaturday(now) },
    { label: t("due.nextWeek"), at: now + 7 * 24 * hour },
  ];
}

/** 09:00 local on the first Saturday after today: from a weekend, the one after it. */
function comingSaturday(now: number) {
  const date = new Date(now);
  const days = (6 - date.getDay() + 7) % 7 || 7;
  date.setDate(date.getDate() + days);
  date.setHours(9, 0, 0, 0);
  return date.getTime();
}
