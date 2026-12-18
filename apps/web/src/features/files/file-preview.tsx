/** What a file looks like where it is listed: a thumbnail for a picture, an icon for the rest. */

import {
  FileArchive,
  FileCode,
  FileHeadphone,
  FileImage,
  FileSpreadsheet,
  FileText,
  FileType,
  File as FileUnknown,
  FileVideoCamera,
} from "lucide-react";
import { useState } from "react";
import { locale, t } from "@/i18n";
import { type FileKind, fileKind } from "./kind";
import { isImage } from "./types";

const ICONS: Record<FileKind, typeof FileUnknown> = {
  image: FileImage,
  video: FileVideoCamera,
  audio: FileHeadphone,
  pdf: FileText,
  sheet: FileSpreadsheet,
  code: FileCode,
  archive: FileArchive,
  text: FileType,
  unknown: FileUnknown,
};

export function FileIcon({ kind, size = 14 }: { kind: FileKind; size?: number }) {
  const Icon = ICONS[kind];
  return <Icon size={size} data-kind={kind} aria-hidden className="shrink-0 text-fg-tertiary" />;
}

/** A square: the picture itself when the browser can draw it (`src`), else the kind's icon. */
export function FilePreview({
  filename,
  contentType,
  src,
}: {
  filename: string;
  contentType: string;
  src?: string;
}) {
  // A picture that will not load leaves its icon, not a broken image.
  const [broken, setBroken] = useState(false);
  return (
    <span className="flex size-9 shrink-0 items-center justify-center overflow-hidden rounded-md bg-control">
      {src && !broken && isImage(contentType) ? (
        <img
          src={src}
          alt=""
          loading="lazy"
          onError={() => setBroken(true)}
          className="size-full object-cover"
        />
      ) : (
        <FileIcon kind={fileKind(filename, contentType)} size={18} />
      )}
    </span>
  );
}

/** "51.52 KB", with two decimals as on the Mac. */
export const fileSize = (bytes: number) => {
  const mega = bytes >= 1024 * 1024;
  return t(mega ? "file.mb" : "file.kb", {
    size: (bytes / (mega ? 1024 * 1024 : 1024)).toLocaleString(locale(), {
      minimumFractionDigits: 2,
      maximumFractionDigits: 2,
      useGrouping: false,
    }),
  });
};
