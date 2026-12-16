/** The files of an issue: open one, add some, take one away. */

import { Paperclip, Trash2 } from "lucide-react";
import type { IssueAttachment } from "@/api/generated";
import { remove, useRecords, useWrite } from "@/api/records";
import { ConfirmButton } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { fileHref } from "@/features/files/links";
import { useWorkspace } from "@/features/workspace/context";
import { locale, t } from "@/i18n";
import { ADMIN, mayDelete } from "@/lib/roles";

/** "51.52 KB", with two decimals as on the Mac. */
const size = (bytes: number) => {
  const mega = bytes >= 1024 * 1024;
  return t(mega ? "file.mb" : "file.kb", {
    size: (bytes / (mega ? 1024 * 1024 : 1024)).toLocaleString(locale(), {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
      useGrouping: false,
    }),
  });
};

export function AttachmentsSection({
  issueId,
  files,
}: {
  issueId: string;
  files: IssueAttachment[];
}) {
  const { id: ws, directory } = useWorkspace();
  const { send } = useWrite();
  const admin = directory.me.role >= ADMIN;
  // The issue's answer does not say who added a file: asked only when it matters.
  const rows = useRecords(
    "attachment",
    { field: "issue_id", value: issueId },
    { enabled: !admin && files.length > 0 },
  );
  const removable = (id: string) =>
    mayDelete(directory.me, rows.data?.find((row) => row.id === id)?.creator_id);
  // Without a file there is only the paperclip under the description.
  if (files.length === 0) return null;
  return (
    <section aria-label={t("file.attachments")} className="-mx-2 mt-1">
      {files.map((file) => (
        <div
          key={file.id}
          className="group mx-2 mb-2 flex items-center rounded-(--radius-card) border border-subtle bg-raised hover:bg-row-hover"
        >
          <a
            href={fileHref(ws, file.id)}
            target="_blank"
            rel="noreferrer"
            className="flex min-w-0 flex-1 items-center gap-3 px-4 py-2"
          >
            <Paperclip size={14} className="text-fg-tertiary" />
            <span className="flex min-w-0 flex-col">
              <span className="truncate text-fg">{file.filename}</span>
              <span className="text-xs text-fg-tertiary">{size(file.size)}</span>
            </span>
          </a>
          {removable(file.id) && (
            <ConfirmButton
              title={t("file.removeTitle")}
              description={t("file.removeNote", { name: file.filename })}
              confirm={t("common.remove")}
              onConfirm={() => send(remove("attachment", file.id))}
              trigger={(open) => (
                <div className="mr-2">
                  <IconButton
                    label={t("common.removeName", { name: file.filename })}
                    onClick={open}
                  >
                    <Trash2 size={14} />
                  </IconButton>
                </div>
              )}
            />
          )}
        </div>
      ))}
    </section>
  );
}
