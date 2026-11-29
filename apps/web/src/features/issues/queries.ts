/** Reading issue lists. */
import { keepPreviousData, useInfiniteQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import type { ListIssuesData } from "@/api/generated";
import { listIssuesInfiniteOptions } from "@/api/generated/@tanstack/react-query.gen";
import { useWorkspace } from "@/features/workspace/context";

export type IssueFilters = Omit<NonNullable<ListIssuesData["query"]>, "cursor">;

export function useIssueList(filters: IssueFilters) {
  const { id } = useWorkspace();
  const query = useInfiniteQuery({
    ...listIssuesInfiniteOptions({ path: { ws: id }, query: filters }),
    initialPageParam: { path: { ws: id } },
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    // Changing a filter keeps the old rows on screen until the new ones arrive.
    placeholderData: keepPreviousData,
  });
  const pages = query.data?.pages;
  const issues = useMemo(() => pages?.flatMap((p) => p.items) ?? [], [pages]);
  // The latest page counted the whole result most recently.
  const last = pages?.at(-1);
  return {
    issues,
    groups: last?.groups ?? [],
    total: last?.total ?? 0,
    isPending: query.isPending,
    error: query.error,
    refetch: query.refetch,
    hasMore: query.hasNextPage,
    loadMore: () => {
      if (query.hasNextPage && !query.isFetchingNextPage) void query.fetchNextPage();
    },
  };
}
