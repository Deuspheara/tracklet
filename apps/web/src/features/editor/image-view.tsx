/** An image inside a text: the picture, its description, and while writing its width. */

import { NodeViewContent, NodeViewWrapper, type ReactNodeViewProps } from "@tiptap/react";
import { fileHref, fileLink, IMAGE_WIDTHS, parseFileLink } from "@/features/files/links";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function ImageView({ node, editor, updateAttributes }: ReactNodeViewProps) {
  const { id: ws } = useWorkspace();
  const file = parseFileLink(node.attrs.src as string | null);
  return (
    <NodeViewWrapper className="image-line">
      {file && (
        <figure contentEditable={false} className="group relative select-none">
          <img
            src={fileHref(ws, file.id)}
            alt={node.textContent}
            style={{ width: `${file.width}%` }}
            className="rounded-md"
          />
          {editor.isEditable && (
            <fieldset
              aria-label={t("editor.imageWidth")}
              className="absolute top-2 left-2 hidden gap-1 rounded-md border border-subtle bg-popover p-1 group-focus-within:flex group-hover:flex"
            >
              {IMAGE_WIDTHS.map((width) => (
                <button
                  key={width}
                  type="button"
                  aria-pressed={width === file.width}
                  onClick={() => updateAttributes({ src: fileLink(file.id, width) })}
                  className="rounded-full px-1.5 text-xs text-fg-secondary hover:bg-popover-hover aria-pressed:bg-brand-soft"
                >
                  {width}%
                </button>
              ))}
            </fieldset>
          )}
        </figure>
      )}
      <NodeViewContent className="image-caption" />
    </NodeViewWrapper>
  );
}
