/** A document being read and written, with the comments on it beside. */

import { MessageSquarePlus } from "lucide-react";
import { useState } from "react";
import { update, useWrite } from "@/api/records";
import type { DocumentRecord } from "@/api/records.gen";
import { EditableText } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import { SavedText } from "@/features/editor/saved-text";
import { useRecordText } from "@/features/editor/use-record-text";
import { t } from "@/i18n";
import { CommentsPanel, type Passage } from "./comments-panel";

export function DocumentView({ document }: { document: DocumentRecord }) {
  const { send } = useWrite();
  const save = useRecordText("document", document.id, "content");
  const [selected, setSelected] = useState<Passage | null>(null);
  const [commenting, setCommenting] = useState<Passage | null>(null);

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
      <div className="min-w-0 flex-1 lg:overflow-y-auto">
        <article className="mx-auto w-full max-w-[808px] px-6 pt-8 pb-16">
          <EditableText
            aria-label={t("documents.title")}
            placeholder={t("documents.untitled")}
            required={false}
            className="mb-3 h-10 w-full border-transparent bg-transparent px-0 text-heading font-semibold"
            value={document.title}
            onSave={(title) => send(update("document", document.id, { title }))}
          />
          <SavedText
            text={document.content}
            save={save}
            what="document"
            label={t("documents.document")}
            placeholder={t("documents.write")}
            className="min-h-64"
            onSelect={(quote, offset) => setSelected(quote.trim() ? { quote, offset } : null)}
          />
          {selected && !commenting && (
            <Button
              size="sm"
              variant="outline"
              className="sticky bottom-3"
              // Keep the words selected while the button is pressed.
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setCommenting(selected)}
            >
              <MessageSquarePlus /> {t("documents.commentSelection")}
            </Button>
          )}
        </article>
      </div>
      <aside
        aria-label={t("documents.comments")}
        className="shrink-0 border-t border-subtle lg:w-[300px] lg:overflow-y-auto lg:border-t-0 lg:border-l"
      >
        <CommentsPanel
          document={document}
          passage={commenting}
          onDone={() => {
            setCommenting(null);
            setSelected(null);
          }}
        />
      </aside>
    </div>
  );
}
