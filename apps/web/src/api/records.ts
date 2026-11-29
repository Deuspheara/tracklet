/**
 * Rows of any kind, typed by the model (`records.gen.ts`). Screens without rules of their own
 * read and write through these: the server applies the same permissions as for the desktop.
 */
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useWorkspace } from "@/features/workspace/context";
import { staleReads } from "@/features/workspace/invalidation";
import { invalidate } from "@/features/workspace/live";
import type { Line, Write } from "./generated";
import { listRecordsOptions, writeRecordsMutation } from "./generated/@tanstack/react-query.gen";
import { readRecords } from "./record-batch";
import type { Records, RichValue } from "./records.gen";

export type ModelName = keyof Records;
/** What a write may set: a rich text is given as its lines. */
export type Fields<M extends ModelName> = Partial<{
  [K in keyof Records[M]]: Records[M][K] extends RichValue ? Line[] : Records[M][K];
}>;

type Loose = Record<string, unknown>;

export const insert = <M extends ModelName>(model: M, fields: Fields<M>, id?: string): Write => ({
  action: "insert",
  model,
  id,
  fields: fields as Loose,
});

/** Change the row these fields name, or create it. */
export const put = <M extends ModelName>(model: M, fields: Fields<M>, id?: string): Write => ({
  action: "put",
  model,
  id,
  fields: fields as Loose,
});

export const update = <M extends ModelName>(model: M, id: string, fields: Fields<M>): Write => ({
  action: "update",
  model,
  id,
  fields: fields as Loose,
});

export const remove = (model: ModelName, id: string): Write => ({ action: "delete", model, id });
export const archive = (model: ModelName, id: string): Write => ({ action: "archive", model, id });
export const unarchive = (model: ModelName, id: string): Write => ({
  action: "unarchive",
  model,
  id,
});

export const text = <M extends ModelName>(
  model: M,
  id: string,
  field: keyof Records[M] & string,
  lines: Line[],
  baseVersion?: string,
): Write => ({ action: "text", model, id, field, lines, base_version: baseVersion });

export interface RecordFilter<M extends ModelName> {
  field: keyof Records[M] & string;
  value: string;
}

/** The rows of `model` you can read, optionally those pointing at one id. */
export function useRecords<M extends ModelName>(
  model: M,
  filter?: RecordFilter<M>,
  options: { enabled?: boolean } = {},
) {
  const { id: ws } = useWorkspace();
  return useQuery({
    ...listRecordsOptions({ path: { ws, model }, query: filter }),
    // Asked for together with whatever else the screen shows (`record-batch`).
    queryFn: () => readRecords(ws, { model, filter }),
    select: (data) => data.rows as unknown as Records[M][],
    ...options,
  });
}

/** Apply writes as one transaction. Failures are reported by the query client. */
export function useWrite() {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const mutation = useMutation({
    mutationFn: writeRecordsMutation().mutationFn,
    onSettled: (_data, _error, { body }) => {
      const models = [...new Set(body.writes.map((w) => w.model))];
      return invalidate(client, ws, staleReads(models), models);
    },
  });
  return {
    /** Resolves to the ids written; rejects when the server refuses. */
    write: (...writes: Write[]) =>
      mutation.mutateAsync({ path: { ws }, body: { writes } }).then((done) => done.ids),
    /** For callers with nothing to do afterwards. */
    send: (...writes: Write[]) => mutation.mutate({ path: { ws }, body: { writes } }),
    isPending: mutation.isPending,
  };
}
