/** New issues you started and kept for later. */

import { FileEdit, Trash2 } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { remove, useRecords, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import { PageHeader } from "@/features/shell/page-header";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { readDraft } from "./model";

export function DraftsPage() {
  const { lookups } = useWorkspace();
  const { createIssue } = useShell();
  const { send } = useWrite();
  const drafts = useRecords("saved_draft");
  const newest = [...(drafts.data ?? [])].sort((a, b) => b.updated_at - a.updated_at);

  return (
    <>
      <PageHeader crumbs={[t("nav.drafts")]} />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {drafts.error && (
          <EmptyState title={t("drafts.loadFailed")}>{errorMessage(drafts.error)}</EmptyState>
        )}
        {drafts.data?.length === 0 && (
          <EmptyState title={t("drafts.empty")} icon={<FileEdit size={32} strokeWidth={1.25} />}>
            {t("drafts.emptyHint")}
          </EmptyState>
        )}
        <ul aria-label={t("nav.drafts")}>
          {newest.map((row) => {
            const data = readDraft(row.data);
            const title = data.title.trim() || data.description.trim() || t("drafts.untitled");
            return (
              <li
                key={row.id}
                className="flex h-12 items-center gap-3 border-b border-subtle pr-4 hover:bg-row-hover"
              >
                <button
                  type="button"
                  onClick={() => createIssue({ saved: { id: row.id, data } })}
                  className="flex h-full min-w-0 flex-1 items-center gap-3 pl-6 text-left"
                >
                  <span className="w-16 shrink-0 text-xs text-fg-tertiary">
                    {lookups.teams.get(data.team)?.key}
                  </span>
                  <span className="truncate font-medium text-fg">{title}</span>
                  <span className="ml-auto shrink-0 text-xs text-fg-tertiary">
                    {ago(row.updated_at)}
                  </span>
                </button>
                <IconButton
                  label={t("drafts.delete", { title })}
                  onClick={() => send(remove("saved_draft", row.id))}
                >
                  <Trash2 size={14} />
                </IconButton>
              </li>
            );
          })}
        </ul>
      </div>
    </>
  );
}
