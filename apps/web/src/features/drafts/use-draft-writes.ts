/** Keeping what the composer holds for later, and dropping it once it is filed. */
import type { Line } from "@/api/generated";
import { insert, remove, update, useWrite } from "@/api/records";
import type { NewIssueForm } from "@/features/issues/create/form";
import { useMarkdown } from "@/features/issues/create/use-markdown";
import type { IssueDraft } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { toDraft } from "./model";

export function useDraftWrites(draft: IssueDraft) {
  const { me } = useWorkspace();
  const { write, send, isPending } = useWrite();
  const { toMarkdown } = useMarkdown();
  const saved = draft.saved?.id;

  return {
    isSaving: isPending,
    save: async (form: NewIssueForm, description: Line[]) => {
      const parent = draft.parentId ?? draft.saved?.data.parent;
      const data = JSON.stringify(toDraft(form, await toMarkdown(description), parent));
      const fields = { data, updated_at: Date.now() };
      await write(
        saved
          ? update("saved_draft", saved, fields)
          : insert("saved_draft", { ...fields, user_id: me }),
      );
    },
    discard: () => {
      if (saved) send(remove("saved_draft", saved));
    },
  };
}
