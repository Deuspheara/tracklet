import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError } from "@/api/errors";
import type { Description, DescriptionConflict } from "@/api/generated";
import { saveDescriptionMutation } from "@/api/generated/@tanstack/react-query.gen";
import type { RichTextEditorProps } from "@/features/editor/rich-text-editor";
import { SavedText } from "@/features/editor/saved-text";
import type { Save } from "@/features/editor/use-saved-text";
import { LinkPreviews } from "@/features/link-previews/link-preview-card";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";

export function DescriptionSection({
  issue,
  description,
  onFiles,
}: {
  issue: string;
  description: Description;
  onFiles: RichTextEditorProps["onFiles"];
}) {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const { mutationFn } = saveDescriptionMutation();
  const mutation = useMutation({ mutationFn, meta: { quiet: true } });

  const save: Save = async (lines, base) => {
    try {
      const done = await mutation.mutateAsync({
        path: { ws, issue },
        body: { lines, base_version: base },
      });
      void invalidate(client, ws, new Set(["getIssue"]));
      return done;
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 409) throw error;
      return { theirs: (error.body as DescriptionConflict).current };
    }
  };

  return (
    <section aria-label={t("issue.description")}>
      <SavedText
        text={description}
        save={save}
        what="description"
        label={t("issue.description")}
        placeholder={t("issue.addDescription")}
        className="min-h-16"
        onFiles={onFiles}
      />
      <LinkPreviews lines={description.lines} />
    </section>
  );
}
