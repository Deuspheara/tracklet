/** A text that saves itself, with what to do when someone else changed it meanwhile. */

import type { Description } from "@/api/generated";
import { Button } from "@/components/ui/button";
import { t } from "@/i18n";
import { RichTextEditor } from "./lazy-editor";
import type { RichTextEditorProps } from "./rich-text-editor";
import { type Save, useSavedText } from "./use-saved-text";

export function SavedText({
  text,
  save,
  what,
  ...editor
}: Pick<RichTextEditorProps, "label" | "placeholder" | "className" | "onFiles" | "onSelect"> & {
  /** As the server last said it stands. */
  text: Description;
  save: Save;
  /** "description" or "document", for the words around it. */
  what: string;
}) {
  const draft = useSavedText(text, save);
  return (
    <>
      {draft.conflict && (
        <div
          role="alert"
          className="mb-3 flex flex-wrap items-center gap-2 rounded-lg border border-warn/40 bg-warn/10 px-3 py-2 text-fg"
        >
          <span className="mr-auto">
            {what === "document" ? t("saved.conflictDocument") : t("saved.conflictDescription")}
          </span>
          <Button size="sm" variant="outline" onClick={draft.takeTheirs}>
            {t("saved.theirs")}
          </Button>
          <Button size="sm" onClick={draft.keepMine}>
            {t("saved.mine")}
          </Button>
        </div>
      )}
      <RichTextEditor
        {...editor}
        content={draft.content}
        revision={draft.revision}
        onLoad={draft.onLoad}
        onChange={draft.onChange}
        onBlur={draft.save}
        onSubmit={draft.save}
      />
      <div
        className="flex h-5 items-center justify-end text-xs text-fg-tertiary"
        aria-live="polite"
      >
        {draft.state === "saving" && t("saved.saving")}
        {draft.state === "failed" && (
          <button type="button" className="text-danger underline" onClick={draft.save}>
            {t("saved.failed", { failure: draft.failure ?? "" })}
          </button>
        )}
      </div>
    </>
  );
}
