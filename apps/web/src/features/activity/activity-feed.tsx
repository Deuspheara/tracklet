/** What happened lately on the issues you made or have, newest first. */

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { errorMessage } from "@/api/errors";
import { getActivityOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { EmptyState } from "@/components/tracklet/empty-state";
import { describeChange } from "@/features/issue-detail/feed";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";

export function ActivityFeed() {
  const { id: ws, slug, lookups } = useWorkspace();
  const query = useQuery(getActivityOptions({ path: { ws } }));
  if (query.error) {
    return (
      <EmptyState title={t("more.activity.loadFailed")}>{errorMessage(query.error)}</EmptyState>
    );
  }
  if (query.data?.length === 0) return <EmptyState title={t("more.activity.empty")} />;
  return (
    <ol aria-label={t("issue.activity")} className="min-h-0 flex-1 overflow-y-auto">
      {query.data?.map((event) => {
        const name = event.change?.actor_name ?? userName(lookups, event.actor_id);
        return (
          <li key={event.id} className="border-b border-subtle">
            <Link
              to="/$slug/issue/$identifier"
              params={{ slug, identifier: event.issue.identifier }}
              className="flex items-center gap-3 px-6 py-2.5 hover:bg-row-hover"
            >
              <Avatar name={name} />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate">
                  <span className="font-mono text-xs text-fg-meta">{event.issue.identifier}</span>{" "}
                  <span className="font-medium text-fg">{event.issue.title}</span>
                </span>
                <span className="truncate text-fg-tertiary">
                  {name}{" "}
                  {event.change
                    ? describeChange(event.change)
                    : t("more.activity.commented", { comment: event.comment ?? "" })}
                </span>
              </span>
              <span className="shrink-0 text-xs text-fg-tertiary">{ago(event.at)}</span>
            </Link>
          </li>
        );
      })}
    </ol>
  );
}
