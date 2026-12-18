/** The files chosen for an issue that does not exist yet; they are sent once it does. */

import { X } from "lucide-react";
import { useEffect, useState } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { FilePreview, fileSize } from "@/features/files/file-preview";
import { contentType, isImage } from "@/features/files/types";
import { t } from "@/i18n";

function Waiting({ file, onRemove }: { file: File; onRemove: () => void }) {
  const type = contentType(file);
  const [src, setSrc] = useState<string>();
  useEffect(() => {
    if (!isImage(type)) return;
    const address = URL.createObjectURL(file);
    setSrc(address);
    return () => URL.revokeObjectURL(address);
  }, [file, type]);
  return (
    <li className="flex min-w-0 items-center gap-3 rounded-(--radius-card) border border-subtle bg-raised py-2 pr-2 pl-3">
      <FilePreview filename={file.name} contentType={type} src={src} />
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-fg">{file.name}</span>
        <span className="text-xs text-fg-tertiary">{fileSize(file.size)}</span>
      </span>
      <IconButton label={t("common.removeName", { name: file.name })} onClick={onRemove}>
        <X size={14} />
      </IconButton>
    </li>
  );
}

export function NewIssueFiles({
  files,
  onChange,
}: {
  files: File[];
  onChange: (files: File[]) => void;
}) {
  if (files.length === 0) return null;
  return (
    <ul
      aria-label={t("file.attachments")}
      className="mt-2 grid max-h-48 grid-cols-1 gap-2 overflow-y-auto sm:grid-cols-2"
    >
      {files.map((file, i) => (
        <Waiting
          // Two files may share a name; the object itself does not change.
          // biome-ignore lint/suspicious/noArrayIndexKey: with the name it is stable enough
          key={`${i}:${file.name}:${file.lastModified}`}
          file={file}
          onRemove={() => onChange(files.filter((other) => other !== file))}
        />
      ))}
    </ul>
  );
}
