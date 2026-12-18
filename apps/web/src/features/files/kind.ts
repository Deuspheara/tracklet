/** What a file is, for its preview: a thumbnail for a picture, an icon for the rest. Pure.
 * The Mac follows the same table. */
import { isImage } from "./types";

export type FileKind =
  | "image"
  | "video"
  | "audio"
  | "pdf"
  | "sheet"
  | "code"
  | "archive"
  | "text"
  | "unknown";

const EXTENSIONS: [FileKind, string][] = [
  ["image", "png jpg jpeg gif webp heic heif svg bmp tif tiff avif"],
  ["video", "mp4 mov webm m4v mkv avi"],
  ["audio", "mp3 wav m4a aac ogg flac"],
  ["pdf", "pdf"],
  ["sheet", "csv tsv xls xlsx ods numbers"],
  [
    "code",
    "json js jsx mjs cjs ts tsx rs py rb go java kt swift c h cpp hpp cs php sh sql html css xml yml yaml toml",
  ],
  ["archive", "zip gz tgz tar bz2 xz 7z rar"],
  ["text", "txt md log rtf doc docx odt pages ppt pptx odp key"],
];

const TYPES: Record<string, FileKind> = {
  "application/pdf": "pdf",
  "application/vnd.ms-excel": "sheet",
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet": "sheet",
  "text/csv": "sheet",
  "application/json": "code",
  "application/zip": "archive",
  "application/gzip": "archive",
  "application/msword": "text",
  "application/vnd.openxmlformats-officedocument.wordprocessingml.document": "text",
  "application/vnd.openxmlformats-officedocument.presentationml.presentation": "text",
};

const FAMILIES = ["image", "video", "audio", "text"] as const;

/** A picture the browser can draw is decided by its type; then the name wins over the type,
 * which browsers get wrong (`.ts` sent as a video, `.csv` as Excel). */
export function fileKind(filename: string, contentType: string): FileKind {
  const type = contentType.split(";")[0]?.trim().toLowerCase() ?? "";
  if (isImage(type)) return "image";
  const dot = filename.lastIndexOf(".");
  const extension = dot < 0 ? "" : filename.slice(dot + 1).toLowerCase();
  const named = EXTENSIONS.find(([, list]) => list.split(" ").includes(extension));
  return named?.[0] ?? TYPES[type] ?? FAMILIES.find((f) => type.startsWith(`${f}/`)) ?? "unknown";
}
