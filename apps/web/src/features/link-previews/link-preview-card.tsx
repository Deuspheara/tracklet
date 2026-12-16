/** A compact card under a text for a link to Figma, Loom, YouTube, Vimeo or Miro. */
import { LayoutDashboard, PenTool, Play } from "lucide-react";
import { useMemo, useState } from "react";
import type { Kind, Line } from "@/api/generated";
import { useWorkspace } from "@/features/workspace/context";
import { previewLinks } from "./links";
import { useLinkPreview, useNearScreen } from "./use-link-preview";

const KIND_ICON: Record<Kind, typeof Play> = {
  design: PenTool,
  video: Play,
  board: LayoutDashboard,
};

export const thumbnailHref = (ws: string, id: string) =>
  `/api/web/workspaces/${ws}/link-previews/${id}/thumbnail`;

/** The cards of a text's links; nothing when none has a preview. */
export function LinkPreviews({ lines }: { lines: readonly Line[] }) {
  const links = useMemo(() => previewLinks(lines), [lines]);
  if (links.length === 0) return null;
  return (
    <div className="mt-2 flex flex-col gap-1.5">
      {links.map((url) => (
        <LinkPreviewCard key={url} url={url} />
      ))}
    </div>
  );
}

export function LinkPreviewCard({ url }: { url: string }) {
  const { id: ws } = useWorkspace();
  const { ref, near } = useNearScreen<HTMLDivElement>();
  const preview = useLinkPreview(url, near);
  const [thumbnailFailed, setThumbnailFailed] = useState(false);
  if (!preview) return <div ref={ref} aria-hidden className="h-0" />;
  const Icon = KIND_ICON[preview.kind];
  const title = preview.title || url;
  const thumbnail = preview.has_thumbnail && !thumbnailFailed;
  return (
    <a
      href={url}
      target="_blank"
      rel="noopener noreferrer"
      data-provider={preview.provider}
      className="group flex h-14 max-w-[480px] items-center gap-3 overflow-hidden rounded-(--radius-card) border border-subtle bg-raised pr-3 hover:bg-row-hover focus-visible:outline-2 focus-visible:outline-brand"
    >
      {thumbnail ? (
        <img
          src={thumbnailHref(ws, preview.id)}
          alt=""
          loading="lazy"
          onError={() => setThumbnailFailed(true)}
          className="h-full w-24 shrink-0 border-r border-subtle object-cover"
        />
      ) : (
        <span className="flex h-full w-14 shrink-0 items-center justify-center border-r border-subtle text-fg-tertiary">
          <Icon size={16} aria-hidden />
        </span>
      )}
      <span className="flex min-w-0 flex-col">
        <span className="truncate text-sm font-medium text-fg">{title}</span>
        <span className="flex items-center gap-1 truncate text-xs text-fg-tertiary">
          <Icon size={11} aria-hidden />
          {preview.provider_name}
          {preview.author && <> · {preview.author}</>}
        </span>
      </span>
    </a>
  );
}
