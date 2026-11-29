/** Saving the rich text of any record, as `SavedText` asks. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { ApiError } from "@/api/errors";
import {
  listRecordsOptions,
  writeRecordsMutation,
} from "@/api/generated/@tanstack/react-query.gen";
import { type ModelName, text } from "@/api/records";
import type { Records, RichValue } from "@/api/records.gen";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import type { Save } from "./use-saved-text";

export function useRecordText<M extends ModelName>(
  model: M,
  id: string,
  field: keyof Records[M] & string,
): Save {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const { mutationFn } = writeRecordsMutation();
  const mutation = useMutation({ mutationFn, meta: { quiet: true } });

  return async (lines, base) => {
    try {
      const done = await mutation.mutateAsync({
        path: { ws },
        body: { writes: [text(model, id, field, lines, base)] },
      });
      void invalidate(client, ws, new Set(), [model]);
      return { version: done.versions[0] ?? base };
    } catch (error) {
      if (!(error instanceof ApiError) || error.status !== 409) throw error;
      const now = await client.fetchQuery({
        ...listRecordsOptions({ path: { ws, model }, query: { field: "id", value: id } }),
        staleTime: 0,
      });
      const row = now.rows[0] as unknown as Record<string, RichValue> | undefined;
      const theirs = row?.[field];
      if (!theirs) throw error;
      return { theirs };
    }
  };
}
