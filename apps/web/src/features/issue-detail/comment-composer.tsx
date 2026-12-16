import { ArrowUp } from "lucide-react";
import { useState } from "react";
import type { Line } from "@/api/generated";
import { isBlank } from "@/features/editor/document";
import { RichTextEditor } from "@/features/editor/lazy-editor";
import type { RichTextEditorProps } from "@/features/editor/rich-text-editor";
import { t } from "@/i18n";

/** The box a comment or a reply is written or rewritten in. ⌘↵ sends. */
export function CommentComposer({
  placeholder,
  busy,
  onSend,
  autoFocus,
  initial = [],
  onCancel,
  onFiles,
}: {
  placeholder: string;
  busy: boolean;
  /** Resolves when the comment is saved; the box empties only then. */
  onSend: (lines: Line[]) => Promise<unknown>;
  autoFocus?: boolean;
  /** The text being rewritten. */
  initial?: Line[];
  /** Given when the box can be dismissed, which also happens on Escape. */
  onCancel?: () => void;
  onFiles?: RichTextEditorProps["onFiles"];
}) {
  const [start, setStart] = useState(initial);
  const [lines, setLines] = useState(initial);
  const [revision, setRevision] = useState(0);
  const blank = isBlank(lines);
  const send = () => {
    if (blank || busy) return;
    onSend(lines).then(
      () => {
        setStart([]);
        setLines([]);
        setRevision((r) => r + 1);
      },
      // The mutation reports why; the text stays.
      () => {},
    );
  };
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Escape reaches here from the editor.
    <div
      className="rounded-lg border border-subtle bg-raised px-4 pt-3 pb-2 focus-within:border-strong"
      onKeyDown={(e) => {
        // The editor's menus use Escape first.
        if (e.key === "Escape" && !e.defaultPrevented && onCancel) {
          e.stopPropagation();
          onCancel();
        }
      }}
    >
      <RichTextEditor
        label={placeholder}
        placeholder={t("comment.sendHint", { placeholder })}
        className="min-h-12"
        content={start}
        revision={revision}
        autoFocus={autoFocus}
        onChange={setLines}
        onSubmit={send}
        onFiles={onFiles}
      />
      <div className="flex items-center justify-end gap-2">
        {onCancel && (
          <button type="button" onClick={onCancel} className="text-fg-tertiary hover:text-fg">
            {t("common.cancel")}
          </button>
        )}
        <button
          type="button"
          aria-label={onCancel ? t("comment.save") : t("comment.send")}
          disabled={blank || busy}
          onClick={send}
          className="ui-button flex size-7 items-center justify-center rounded-full bg-control text-fg hover:bg-brand hover:text-brand-fg disabled:pointer-events-none disabled:opacity-40"
        >
          <ArrowUp size={14} />
        </button>
      </div>
    </div>
  );
}
