/** What the document held after each stretch of editing, and a way back to any of them. */

import { useState } from "react";
import { text, update, useRecords, useWrite } from "@/api/records";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { RichTextEditor } from "@/features/editor/lazy-editor";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { titleOf } from "./queries";

export function HistoryDialog({
  documentId,
  onClose,
}: {
  documentId: string;
  onClose: () => void;
}) {
  const { lookups } = useWorkspace();
  const rows = useRecords("document_version", { field: "document_id", value: documentId });
  const { write } = useWrite();
  const versions = [...(rows.data ?? [])].sort((a, b) => b.created_at - a.created_at);
  const [chosen, setChosen] = useState<string | null>(null);
  const shown = versions.find((v) => v.id === chosen) ?? versions[0];

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent showCloseButton={false} className="gap-3 p-5 sm:max-w-3xl">
        <DialogTitle>{t("documents.history")}</DialogTitle>
        {versions.length === 0 ? (
          <p className="text-fg-tertiary">
            {rows.isPending ? t("common.loading") : t("documents.noVersions")}
          </p>
        ) : (
          <div className="flex max-h-[60vh] gap-4">
            <ul aria-label={t("documents.versions")} className="w-48 shrink-0 overflow-y-auto">
              {versions.map((v) => (
                <li key={v.id}>
                  <button
                    type="button"
                    aria-current={v === shown || undefined}
                    onClick={() => setChosen(v.id)}
                    className="flex w-full flex-col rounded-(--radius-item) px-2 py-1.5 text-left hover:bg-popover-hover aria-[current]:bg-control-active"
                  >
                    <span className="text-fg">{ago(v.created_at)}</span>
                    <span className="text-xs text-fg-tertiary">
                      {userName(lookups, v.author_id)}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
            {shown && (
              <div className="min-w-0 flex-1 overflow-y-auto rounded-lg border border-subtle p-4">
                <h3 className="mb-2 text-title font-semibold text-fg">{titleOf(shown)}</h3>
                <RichTextEditor
                  editable={false}
                  content={shown.content.lines}
                  revision={shown.id}
                />
              </div>
            )}
          </div>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="outline" onClick={onClose}>
            {t("common.close")}
          </Button>
          <Button
            disabled={!shown}
            onClick={() => {
              if (!shown) return;
              void write(
                update("document", documentId, { title: shown.title }),
                text("document", documentId, "content", shown.content.lines),
              ).then(onClose);
            }}
          >
            {t("documents.restore")}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}
