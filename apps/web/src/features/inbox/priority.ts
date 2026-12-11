/**
 * The inbox's tabs: what needs attention and the rest, by a rule you choose, kept in this
 * browser as the desktop keeps it on the computer. Pure but for reading and writing the rule.
 */

import { z } from "zod";
import type { InboxItem } from "@/api/generated";
import { t } from "@/i18n";

/** Reminders are your own, whoever the agents setting is about. */
const REMINDER = 4;

/** By `InboxItem.kind`, in the order the rule lists them. */
export const KINDS: [number, string][] = [
  [0, t("inbox.kind.assignments")],
  [1, t("inbox.kind.mentions")],
  [4, t("inbox.kind.reminders")],
  [3, t("inbox.kind.comments")],
  [2, t("inbox.kind.status")],
  [6, t("inbox.kind.reactions")],
  [7, t("inbox.kind.documents")],
];

const rule = z.object({
  kinds: z.array(z.number()).catch([0, 1, REMINDER]),
  /** Whether those kinds count when an agent is behind them. */
  agents: z.boolean().catch(true),
  /** Anything about an urgent issue. */
  urgent: z.boolean().catch(true),
});
export type Rule = z.infer<typeof rule>;

export const defaultRule = (): Rule => rule.parse({});

export function needsAttention(item: InboxItem, chosen: Rule): boolean {
  const own = item.kind === REMINDER;
  const byKind = chosen.kinds.includes(item.kind) && (own || chosen.agents || !item.from_agent);
  return byKind || (chosen.urgent && item.priority === 1);
}

export type Tab = "all" | "priority" | "other";

export interface Shown {
  tab: Tab;
  unreadOnly: boolean;
  oldestFirst?: boolean;
}

export function shownIn(
  items: InboxItem[],
  { tab, unreadOnly, oldestFirst = false }: Shown,
  chosen: Rule,
) {
  const shown = items.filter(
    (item) =>
      (!unreadOnly || !item.read) &&
      (tab === "all" || needsAttention(item, chosen) === (tab === "priority")),
  );
  // The server sends the newest first.
  return oldestFirst ? shown.reverse() : shown;
}

const KEY = "tracklet.inbox-rule";

export function readRule(): Rule {
  try {
    return rule.parse(JSON.parse(localStorage.getItem(KEY) ?? "{}"));
  } catch {
    return defaultRule();
  }
}

export function keepRule(chosen: Rule) {
  try {
    localStorage.setItem(KEY, JSON.stringify(chosen));
  } catch {
    // Without storage the choice lasts as long as the page.
  }
}
