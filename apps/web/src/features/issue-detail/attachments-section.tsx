/** The files of an issue: open one, add some, take one away. */
import { Paperclip, Trash2 } from "lucide-react";
import type { IssueAttachment } from "@/api/generated";
import { remove, useWrite } from "@/api/records";
import { ConfirmButton } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { fileHref } from "@/features/files/links";
import { useWorkspace } from "@/features/workspace/context";
import { Section } from "./section";

const size = (bytes: number) =>
  bytes < 1024 * 1024
    ? `${Math.max(1, Math.round(bytes / 1024))} KB`
    : `${(bytes / 1024 / 1024).toFixed(1)} MB`;

export function AttachmentsSection({ files }: { files: IssueAttachment[] }) {
  const { id: ws } = useWorkspace();
  const { send } = useWrite();
  // Without a file there is only the paperclip under the description.
  if (files.length === 0) return null;
  return (
    <Section title="Attachments">
      {files.map((file) => (
        <div key={file.id} className="group flex items-center rounded-md hover:bg-row-hover">
          <a
            href={fileHref(ws, file.id)}
            target="_blank"
            rel="noreferrer"
            className="flex h-(--size-sub-row-h) min-w-0 flex-1 items-center gap-2.5 px-2"
          >
            <Paperclip size={14} className="text-fg-tertiary" />
            <span className="truncate text-fg">{file.filename}</span>
            <span className="ml-auto shrink-0 text-xs text-fg-tertiary">{size(file.size)}</span>
          </a>
          <ConfirmButton
            title="Remove this file?"
            description={`${file.filename} will no longer be attached to the issue.`}
            confirm="Remove"
            onConfirm={() => send(remove("attachment", file.id))}
            trigger={(open) => (
              <div className="mr-1 opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
                <IconButton label={`Remove ${file.filename}`} onClick={open}>
                  <Trash2 size={14} />
                </IconButton>
              </div>
            )}
          />
        </div>
      ))}
    </Section>
  );
}
