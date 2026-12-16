/** The journal: changes, comments and new issues, newest first, and taking one back.
 * Read with a schema of its own until the server's description has these two calls. */

import { infiniteQueryOptions } from "@tanstack/react-query";
import { z } from "zod";
import { web } from "@/api/core";

const change = z.object({
  id: z.string(),
  actor_id: z.string(),
  actor_name: z.string(),
  field: z.string(),
  from: z.string().nullish(),
  to: z.string().nullish(),
  created_at: z.number(),
});
const why = z.enum(["changed_since", "touched_by_others", "not_reversible", "no_right"]);
const entry = z.object({
  id: z.string(),
  at: z.number(),
  kind: z.enum(["created", "change", "comment"]),
  actor: z.object({
    id: z.string(),
    name: z.string(),
    type: z.enum(["person", "agent", "connector", "tracklet"]),
  }),
  via: z.string().nullish(),
  issue: z.object({ id: z.string(), identifier: z.string(), title: z.string() }),
  change: change.nullish(),
  comment: z.string().nullish(),
  undo: z.object({ can: z.boolean(), why: why.nullish() }),
});
const page = z.object({ items: z.array(entry), next_cursor: z.string().nullish() });

export type Entry = z.infer<typeof entry>;
export type Why = z.infer<typeof why>;
export type Who = "all" | "people" | "agents";

export const journalOptions = (ws: string, who: Who, mine: boolean) =>
  infiniteQueryOptions({
    // Named like the generated reads, so that changes heard of refetch it.
    queryKey: [{ _id: "getJournal", path: { ws }, query: { who, mine } }] as const,
    queryFn: ({ pageParam }) => {
      const asked = new URLSearchParams({ who, mine: String(mine) });
      if (pageParam) asked.set("cursor", pageParam);
      return web("GET", `/workspaces/${ws}/journal?${asked}`, page);
    },
    initialPageParam: "",
    getNextPageParam: (last) => last.next_cursor ?? undefined,
  });

export const undoEntry = (ws: string, id: string) =>
  web("POST", `/workspaces/${ws}/journal/${id}/undo`, z.unknown());
