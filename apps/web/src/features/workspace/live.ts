/**
 * Keeps the queries of one workspace current: the server's event stream says what changed and up
 * to which point of the log, and each query shown that does not hold it yet is brought up to
 * date, as little of it as the change asks for (`invalidation`). It also tells where the others
 * are (`presence`).
 */
import { type Query, type QueryClient, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { forget, heard, newestOf, reflect, reflectedBy, watching } from "@/api/freshness";
import {
  type ChangeEvent,
  type IssuePage,
  type IssueSummary,
  listIssues,
  type PresenceEvent,
  type ReadyEvent,
} from "@/api/generated";
import { hear, listening } from "@/features/presence/store";
import { sessionQuery } from "@/features/session/session";
import { type Change, changeOf, type Held, merge, plan, type ReadId } from "./invalidation";

/** Changes arriving this close together are handled as one. */
const SETTLE_MS = 120;
/** As many rows as one request names; with more to read, the lists are read again. */
const ROWS_MAX = 200;
/** Every row asked for by id, whatever a list's options would leave out. */
const ANY_ROW = JSON.stringify({
  grouping: "None",
  ordering: "Manual",
  completed: "All",
  show_sub_issues: true,
});

interface Key {
  _id?: ReadId;
  path?: { ws?: string; model?: string };
  query?: Held["query"];
}

const keyOf = (query: Query) => (query.queryKey[0] ?? {}) as Key;

/** The cached reads of workspace `ws`. */
const readsOf = (client: QueryClient, ws: string) =>
  client.getQueryCache().findAll({
    predicate: (query) => {
      const key = keyOf(query);
      return !!key._id && key.path?.ws === ws;
    },
  });

/** Wait for whatever is being read for `query`: it may hold the change already. */
async function settled(query: Query) {
  while (query.state.fetchStatus === "fetching") {
    await query.promise?.catch(() => {});
  }
}

const holds = (query: Query, cursor: number | undefined) => {
  const at = reflectedBy(query.state.data);
  return cursor !== undefined && at !== undefined && at >= cursor;
};

/** The most rows one request for a list can ask for. */
const PAGE_MAX = 1000;

interface Scrolled {
  pages: IssuePage[];
  pageParams: unknown[];
}

/**
 * A scrolled list is read again a page at a time, each waiting for the one before. Make its pages
 * one, asked for as such, so that reading it again is a single request.
 */
export function collapsed(data: Scrolled): Scrolled {
  const last = data.pages.at(-1);
  const items = data.pages.flatMap((p) => p.items);
  if (data.pages.length < 2 || !last || items.length > PAGE_MAX) return data;
  return { pages: [{ ...last, items }], pageParams: [{ query: { limit: items.length } }] };
}

function again(client: QueryClient, query: Query) {
  const data = query.state.data as Partial<Scrolled> | undefined;
  if (keyOf(query)._id === "listIssues" && data?.pages && query.state.fetchStatus === "idle") {
    client.setQueryData(query.queryKey, collapsed(data as Scrolled));
  }
  return client.invalidateQueries(
    { queryKey: query.queryKey, exact: true },
    { cancelRefetch: false },
  );
}

/** Read `query` again unless what it holds reaches `cursor`. */
async function bring(client: QueryClient, query: Query, cursor: number | undefined) {
  await settled(query);
  if (!holds(query, cursor)) await again(client, query);
}

/**
 * Bring the named screens' reads of workspace `ws`, and the record listings of the changed
 * `models`, up to the newest point heard of: for a write of this page, whose answer said it.
 */
export async function invalidate(
  client: QueryClient,
  ws: string,
  reads: Set<ReadId>,
  models: string[] = [],
) {
  const cursor = newestOf(ws);
  const wanted = readsOf(client, ws).filter((query) => {
    const key = keyOf(query);
    return key._id === "listRecords"
      ? models.includes(key.path?.model ?? "")
      : reads.has(key._id as ReadId);
  });
  await Promise.all(wanted.map((query) => bring(client, query, cursor)));
}

/** Every read of `ws` that does not reach `cursor`, after a gap or a change of access. */
const bringAll = (client: QueryClient, ws: string, cursor: number | undefined) =>
  Promise.all(readsOf(client, ws).map((query) => bring(client, query, cursor)));

/** The rows of `data` as `now` has them, in the places they stand. */
function replaced<T>(data: T, now: Map<string, IssueSummary>): T {
  const page = (p: IssuePage): IssuePage => ({
    ...p,
    items: p.items.map((i) => now.get(i.id) ?? i),
  });
  const held = data as { pages?: IssuePage[] };
  return (held.pages ? { ...held, pages: held.pages.map(page) } : page(data as IssuePage)) as T;
}

/** The answers a query's data is made of: the pages of a scrolled list, or the one. */
const answers = (query: Query) =>
  (query.state.data as { pages?: unknown[] } | undefined)?.pages ?? [query.state.data];

/**
 * A change up to `cursor` that left `query` as it is: what was read of it still holds. What was
 * changed here and not read since stays marked so.
 */
function stands(query: Query, cursor: number) {
  for (const answer of answers(query)) {
    if ((reflectedBy(answer) ?? cursor) < cursor) reflect(answer, cursor);
  }
}

/** Read the changed rows once and put them into every list that shows them. */
async function patch(
  client: QueryClient,
  ws: string,
  lists: { query: Query; rows: string[] }[],
  cursor: number,
) {
  const ids = [...new Set(lists.flatMap((l) => l.rows))];
  const rows =
    ids.length <= ROWS_MAX
      ? await listIssues({
          path: { ws },
          query: { ids: ids.join(","), display: ANY_ROW, limit: ROWS_MAX },
          throwOnError: true,
        }).then(
          (answer) => new Map(answer.data.items.map((i) => [i.id, i])),
          () => null,
        )
      : null;
  await Promise.all(
    lists.map(async ({ query, rows: wanted }) => {
      await settled(query);
      if (holds(query, cursor) || query.state.isInvalidated) return;
      // A row that was not answered has left the list, or only its own query may show it.
      if (!rows || wanted.some((id) => !rows.has(id))) return again(client, query);
      client.setQueryData(query.queryKey, (data: unknown) => replaced(data, rows));
      for (const answer of answers(query)) reflect(answer, cursor);
    }),
  );
}

/** Make of every cached read of `ws` what `change`, complete up to `cursor`, asks for. */
export async function apply(client: QueryClient, ws: string, change: Change, cursor: number) {
  const lists: { query: Query; rows: string[] }[] = [];
  await Promise.all(
    readsOf(client, ws).map(async (query) => {
      await settled(query);
      if (holds(query, cursor)) return;
      // Already to be read again: ask once more, in case the last attempt failed.
      if (query.state.isInvalidated) return again(client, query);
      const key = keyOf(query);
      const what = plan(
        {
          id: key._id as ReadId,
          model: key.path?.model,
          query: key.query,
          data: query.state.data,
        },
        change,
      );
      if (what === "keep") stands(query, cursor);
      else if (what === "refetch") await again(client, query);
      else lists.push({ query, rows: what.patch });
    }),
  );
  if (lists.length) await patch(client, ws, lists, cursor);
}

/** Watch workspace `ws`. Returns whether the stream is connected. */
export function useLiveUpdates(ws: string): boolean {
  const client = useQueryClient();
  const [online, setOnline] = useState(true);

  useEffect(() => {
    const source = new EventSource(`/api/web/workspaces/${ws}/events`);
    let pending: { change: Change; cursor: number } | undefined;
    let timer: ReturnType<typeof setTimeout> | undefined;
    /** How far the stream has told, so that a log gone back is noticed. */
    let told: number | undefined;

    const reached = (cursor: number) => {
      told = cursor;
      heard(ws, cursor);
    };
    const flush = () => {
      timer = undefined;
      const next = pending;
      pending = undefined;
      if (next) void apply(client, ws, next.change, next.cursor);
    };
    source.addEventListener("ready", (event) => {
      const ready = JSON.parse(event.data) as ReadyEvent;
      const replaced = told !== undefined && ready.cursor < told;
      if (replaced) forget(ws);
      reached(ready.cursor);
      watching(ws, true);
      listening(ws, true);
      setOnline(true);
      // A resumed stream has said what was missed. Otherwise anything read before this point
      // may have missed a change.
      if (!ready.resumed) void bringAll(client, ws, replaced ? undefined : ready.cursor);
    });
    source.addEventListener("change", (event) => {
      const said = JSON.parse(event.data) as ChangeEvent;
      reached(said.cursor);
      const change = changeOf(said);
      pending = {
        change: pending ? merge(pending.change, change) : change,
        cursor: said.cursor,
      };
      timer ??= setTimeout(flush, SETTLE_MS);
    });
    source.addEventListener("presence", (event) =>
      hear(ws, JSON.parse(event.data) as PresenceEvent),
    );
    source.addEventListener("resync", (event) => {
      const cursor = Number(event.lastEventId);
      const known = Number.isFinite(cursor) && event.lastEventId !== "";
      const gone = known && told !== undefined && cursor < told;
      if (gone) forget(ws);
      if (known) reached(cursor);
      void bringAll(client, ws, known && !gone ? cursor : undefined);
    });
    source.onerror = () => {
      watching(ws, false);
      listening(ws, false);
      setOnline(false);
      // Refused rather than dropped, so the browser will not try again. Ask who is signed in:
      // if the session ended, the answer clears the screen.
      if (source.readyState === EventSource.CLOSED) {
        void client.fetchQuery({ ...sessionQuery(), staleTime: 0 }).catch(() => {});
      }
    };

    return () => {
      clearTimeout(timer);
      watching(ws, false);
      listening(ws, false);
      source.close();
    };
  }, [client, ws]);

  return online;
}
