/** What a change would write, field by field, next to what is there now. */

import { type Key, t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";

export type Change = { field: string; from?: string | null; to?: string | null };

const NAMES: Record<string, Key> = {
  title: "agentSettings.field.title",
  description: "agentSettings.field.description",
  comment: "agentSettings.field.comment",
  priority: "agentSettings.field.priority",
  state_id: "agentSettings.field.state",
  assignee_id: "agentSettings.field.assignee",
  delegate_agent_id: "feed.what.delegate",
  label_ids: "agentSettings.field.labels",
  project_id: "feed.what.project",
  milestone: "feed.what.milestone",
  cycle_id: "feed.what.cycle",
  parent_id: "feed.what.parent",
  estimate: "feed.what.estimate",
  due_date: "feed.what.dueDate",
};

/** The server says priorities in English, in this order. */
const SENT_PRIORITIES = ["No priority", "Urgent", "High", "Medium", "Low"];

export const named = (field: string) =>
  NAMES[field] ? t(NAMES[field]) : field.replaceAll("_", " ");

const said = (field: string, value?: string | null) =>
  field === "priority" && value ? (PRIORITIES[SENT_PRIORITIES.indexOf(value)] ?? value) : value;

function Value({
  field,
  caption,
  value,
}: {
  field: string;
  caption: string;
  value?: string | null;
}) {
  return (
    <div className="min-w-0 flex-1 rounded-(--radius-item) border border-border px-2.5 py-1.5">
      <span className="block text-xs text-fg-tertiary">{caption}</span>
      <span className="block max-h-40 overflow-y-auto whitespace-pre-wrap break-words">
        {said(field, value) || t("common.none")}
      </span>
    </div>
  );
}

export function BeforeAfter({
  changes,
  created,
  compact,
}: {
  changes: Change[];
  /** The row does not exist yet, so nothing was there before. */
  created?: boolean;
  /** One line per field, the old value struck through before the new one. */
  compact?: boolean;
}) {
  if (compact) {
    return (
      <dl className="flex flex-col gap-1.5">
        {changes.map(({ field, from, to }) => (
          <div key={field} className="flex gap-2.5 max-sm:flex-col max-sm:gap-0.5">
            <dt className="w-24 shrink-0 text-xs leading-5 text-fg-tertiary">{named(field)}</dt>
            <dd className="max-h-40 min-w-0 overflow-y-auto whitespace-pre-wrap break-words">
              {!created && field !== "comment" && (
                <>
                  <span className="sr-only">{t("agentSettings.before")} </span>
                  <del className="text-fg-tertiary">{said(field, from) || t("common.none")}</del>
                  <span aria-hidden="true" className="px-2 text-fg-quaternary">
                    →
                  </span>
                  <span className="sr-only"> {t("agentSettings.after")} </span>
                </>
              )}
              <span className="font-medium text-fg">{said(field, to) || t("common.none")}</span>
            </dd>
          </div>
        ))}
      </dl>
    );
  }
  return (
    <dl className="flex flex-col gap-2">
      {changes.map(({ field, from, to }) => (
        <div key={field} className="flex flex-col gap-1">
          <dt className="text-xs font-medium text-fg-secondary">{named(field)}</dt>
          <dd className="flex flex-col gap-1 sm:flex-row sm:gap-2">
            {/* A comment is only ever added. */}
            {!created && field !== "comment" && (
              <Value field={field} caption={t("agentSettings.before")} value={from} />
            )}
            <Value field={field} caption={t("agentSettings.after")} value={to} />
          </dd>
        </div>
      ))}
    </dl>
  );
}
