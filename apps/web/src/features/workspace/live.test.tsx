import { InfiniteQueryObserver, QueryClientProvider } from "@tanstack/react-query";
import { renderHook } from "@testing-library/react";
import { HttpResponse, http } from "msw";
import type { ReactNode } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { listIssuesInfiniteOptions } from "@/api/generated/@tanstack/react-query.gen";
import { testClient } from "@/test/render";
import { api, server } from "@/test/server";
import { invalidate, useLiveUpdates } from "./live";

let source: Stream;

class Stream {
  static readonly CLOSED = 2;
  readyState = 0;
  onerror: (() => void) | null = null;
  constructor() {
    source = this;
  }
  addEventListener() {}
  close() {}
}

afterEach(() => vi.unstubAllGlobals());

test("asks who is signed in once the browser gives the stream up, not while it retries", async () => {
  vi.stubGlobal("EventSource", Stream);
  const asked = vi.fn();
  server.use(
    http.get(api("/session"), () => {
      asked();
      return HttpResponse.json({ error: "signed out" }, { status: 401 });
    }),
  );
  const client = testClient();
  renderHook(() => useLiveUpdates("w1"), {
    wrapper: ({ children }: { children: ReactNode }) => (
      <QueryClientProvider client={client}>{children}</QueryClientProvider>
    ),
  });

  source.onerror?.();
  expect(asked).not.toHaveBeenCalled();

  source.readyState = Stream.CLOSED;
  source.onerror?.();
  await vi.waitFor(() => expect(asked).toHaveBeenCalled());
});

test("reads a list scrolled over several pages again in one request", async () => {
  const asked: string[] = [];
  server.use(
    http.get(api("/workspaces/w1/issues"), ({ request }) => {
      const query = new URL(request.url).searchParams;
      asked.push(`${query.get("cursor") ?? "start"}:${query.get("limit") ?? "-"}`);
      const from = Number(query.get("cursor") ?? 0);
      const to = Math.min(5, from + Number(query.get("limit") ?? 2));
      return HttpResponse.json({
        items: Array.from({ length: to - from }, (_, i) => ({ id: `i${from + i}` })),
        groups: [],
        total: 5,
        next_cursor: to < 5 ? String(to) : null,
      });
    }),
  );
  const client = testClient();
  const list = new InfiniteQueryObserver(client, {
    ...listIssuesInfiniteOptions({ path: { ws: "w1" } }),
    initialPageParam: { path: { ws: "w1" } },
    getNextPageParam: (last) => last.next_cursor ?? undefined,
    staleTime: Number.POSITIVE_INFINITY,
  });
  const off = list.subscribe(() => {});
  await vi.waitFor(() => expect(list.getCurrentResult().isSuccess).toBe(true));
  await list.fetchNextPage();
  asked.length = 0;

  await invalidate(client, "w1", new Set(["listIssues"]));
  expect(asked).toEqual(["start:4"]);
  expect(list.getCurrentResult().data?.pages.flatMap((p) => p.items)).toHaveLength(4);

  // What follows is still read a page at a time, from where the rows end.
  await list.fetchNextPage();
  expect(asked).toEqual(["start:4", "4:-"]);
  expect(list.getCurrentResult().data?.pages.flatMap((p) => p.items)).toHaveLength(5);
  off();
});
