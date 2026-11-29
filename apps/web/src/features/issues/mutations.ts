/** Changing issues. Property changes show at once and roll back if the server refuses. */
import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { IssuePatch } from "@/api/generated";
import { updateIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { record } from "@/features/undo/store";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { type CachedIssues, findCached, inverse, patchCached } from "./patch";

/** `record: false` for changes that must not join the undo history. */
export function useUpdateIssue({ record: kept = true } = {}) {
  const { id: ws } = useWorkspace();
  const client = useQueryClient();
  const generated = updateIssueMutation();
  const affected = {
    predicate: ({ queryKey }: { queryKey: readonly unknown[] }) => {
      const key = queryKey[0] as { _id?: string; path?: { ws?: string } };
      return key.path?.ws === ws && (key._id === "listIssues" || key._id === "getIssue");
    },
  };

  const mutation = useMutation({
    mutationFn: generated.mutationFn,
    // Changes to one workspace are sent in the order they were made.
    scope: { id: `issues:${ws}` },
    onMutate: async ({ path, body }) => {
      await client.cancelQueries(affected);
      const before = client.getQueriesData<CachedIssues>(affected);
      for (const [key, data] of before) {
        if (data) {
          client.setQueryData(key, patchCached(data, path.issue, body as IssuePatch));
        }
      }
      return { before };
    },
    onError: (_error, _variables, context) => {
      for (const [key, data] of context?.before ?? []) client.setQueryData(key, data);
    },
    onSettled: () =>
      invalidate(client, ws, new Set(["listIssues", "getIssue", "listProjects", "listCycles"])),
  });

  /** How the issue stands now, if any screen holds it. */
  const standing = (id: string) => {
    for (const [, data] of client.getQueriesData<CachedIssues>(affected)) {
      const found = data && findCached(data, id);
      if (found) return found;
    }
    return undefined;
  };

  /** `issue` is the issue's id. */
  return (issue: string, body: IssuePatch) => {
    const before = kept ? standing(issue) : undefined;
    if (before) {
      record(ws, {
        kind: "patch",
        what: before.identifier,
        changes: [{ id: issue, before: inverse(before, body), after: body }],
      });
    }
    mutation.mutate({ path: { ws, issue }, body });
  };
}
