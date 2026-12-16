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

function Value({
  field,
  caption,
  value,
}: {
  field: string;
  caption: string;
  value?: string | null;
}) {
  const said =
    field === "priority" && value ? (PRIORITIES[SENT_PRIORITIES.indexOf(value)] ?? value) : value;
  return (
    <div className="min-w-0 flex-1 rounded-(--radius-item) border border-border px-2.5 py-1.5">
      <span className="block text-xs text-fg-tertiary">{caption}</span>
      <span className="block max-h-40 overflow-y-auto whitespace-pre-wrap break-words">
        {said || t("common.none")}
      </span>
    </div>
  );
}

export function BeforeAfter({
  changes,
  created,
}: {
  changes: Change[];
  /** The row does not exist yet, so nothing was there before. */
  created?: boolean;
}) {
  return (
    <dl className="flex flex-col gap-2">
      {changes.map(({ field, from, to }) => (
        <div key={field} className="flex flex-col gap-1">
          <dt className="text-xs font-medium text-fg-secondary">
            {NAMES[field] ? t(NAMES[field]) : field.replaceAll("_", " ")}
          </dt>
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
