/** The document a notification is about, read beside the inbox. */

import { Link } from "@tanstack/react-router";
import { EmptyState } from "@/components/tracklet/empty-state";
import { titleOf, useDocuments } from "@/features/documents/queries";
import { RichTextEditor } from "@/features/editor/rich-text-editor";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function DocumentPreview({ documentId }: { documentId: string }) {
  const { slug } = useWorkspace();
  const { documents, isPending } = useDocuments();
  const document = documents.find((d) => d.id === documentId);
  if (!document) return isPending ? null : <EmptyState title={t("inbox.documentGone")} />;
  return (
    <article className="min-h-0 flex-1 overflow-y-auto px-8 py-8">
      <Link
        to="/$slug/document/$id"
        params={{ slug, id: document.id }}
        className="text-text-link hover:underline"
      >
        {t("inbox.openDocument")}
      </Link>
      <h2 className="my-3 text-heading font-semibold text-fg">{titleOf(document)}</h2>
      <RichTextEditor
        editable={false}
        content={document.content.lines}
        revision={document.content.version}
      />
    </article>
  );
}
