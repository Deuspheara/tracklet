/** A look at an issue without leaving the list: Space opens and closes it. */

import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { X } from "lucide-react";
import { getIssueOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { IconButton } from "@/components/tracklet/icon-button";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { RichTextEditor } from "@/features/editor/rich-text-editor";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";

export function PeekPanel({ identifier, onClose }: { identifier: string; onClose: () => void }) {
  const { id: ws, slug, lookups } = useWorkspace();
  const query = useQuery(getIssueOptions({ path: { ws, issue: identifier } }));
  const detail = query.data;
  const state = detail ? lookups.states.get(detail.issue.state_id) : undefined;
  const assignee = detail?.issue.assignee_id
    ? lookups.users.get(detail.issue.assignee_id)
    : undefined;

  return (
    <aside
      aria-label={t("more.peek")}
      className="absolute top-2 right-2 bottom-2 z-20 flex w-[440px] max-w-[calc(100%-16px)] flex-col rounded-lg border border-strong bg-popover shadow-xl"
    >
      <header className="flex h-11 shrink-0 items-center justify-between border-b border-subtle pr-2 pl-4">
        <Link
          to="/$slug/issue/$identifier"
          params={{ slug, identifier }}
          className="font-mono text-xs text-fg-meta hover:text-fg"
        >
          {t("more.peek.open", { identifier })}
        </Link>
        <IconButton label={t("more.peek.close")} onClick={onClose}>
          <X size={15} />
        </IconButton>
      </header>
      {detail && (
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          <h2 className="text-title font-semibold text-fg">{detail.issue.title}</h2>
          <dl className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 text-fg-secondary">
            <dt className="sr-only">{t("field.status")}</dt>
            <dd className="flex items-center gap-1.5">
              <StatusIcon kind={state?.kind ?? 1} />
              {state?.name}
            </dd>
            <dt className="sr-only">{t("field.priority")}</dt>
            <dd className="flex items-center gap-1.5">
              <PriorityIcon priority={detail.issue.priority} />
              {PRIORITIES[detail.issue.priority]}
            </dd>
            <dt className="sr-only">{t("issue.assignee")}</dt>
            <dd className="flex items-center gap-1.5">
              {assignee ? <Avatar name={assignee.name} size={16} /> : <NoAvatar size={14} />}
              {assignee?.name ?? t("more.peek.unassigned")}
            </dd>
          </dl>
          <div className="mt-4">
            <RichTextEditor
              editable={false}
              content={detail.description.lines}
              revision={`${detail.issue.id}:${detail.description.version}`}
            />
          </div>
          {detail.comments.length > 0 && (
            <ul aria-label={t("more.peek.comments")} className="mt-4 flex flex-col gap-2">
              {detail.comments.map((c) => (
                <li key={c.id} className="rounded-lg border border-subtle p-3">
                  <p className="mb-1 font-medium text-fg">{userName(lookups, c.author_id)}</p>
                  <RichTextEditor editable={false} content={c.lines} revision={c.id} />
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </aside>
  );
}
