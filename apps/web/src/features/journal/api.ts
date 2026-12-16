/** The journal: changes, comments and new issues, newest first. */

import { getJournalInfiniteOptions } from "@/api/generated/@tanstack/react-query.gen";

export type Who = "all" | "people" | "agents";

export const journalOptions = (ws: string, who: Who, mine: boolean) => ({
  ...getJournalInfiniteOptions({ path: { ws }, query: { who, mine } }),
  initialPageParam: { path: { ws } },
  getNextPageParam: (last: { next_cursor?: string | null }) => last.next_cursor ?? undefined,
});
