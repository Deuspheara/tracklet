/**
 * How current each cached answer is. The server says on every answer about a workspace up to
 * which point of its log the answer holds (`x-tracklet-cursor`), and the event stream says
 * what changed after which point; together they tell whether a query still stands without
 * asking again.
 *
 * Holds, per workspace, the newest point heard of and whether the event stream is connected;
 * per answer, the point it reflects.
 */
import { replaceEqualDeep } from "@tanstack/react-query";

export const CURSOR_HEADER = "x-tracklet-cursor";

/** How long an answer counts as current while nothing says otherwise. */
const UNWATCHED_MS = 30_000;
/**
 * For answers that also change as time passes (a snooze ends, an issue leaves "completed this
 * week"), which no event says.
 */
const CLOCK_MS = 5 * 60_000;

/** Reads of a workspace the event stream covers, and whether the clock changes them too. */
const WATCHED: Record<string, "events" | "events and clock"> = {
  getDirectory: "events",
  getIssue: "events",
  listProjects: "events",
  getArchive: "events",
  getActivity: "events",
  listRecords: "events",
  listIssues: "events and clock",
  listCycles: "events and clock",
  getInbox: "events and clock",
  getShell: "events and clock",
  listTriage: "events and clock",
  getInsights: "events and clock",
  getProgress: "events and clock",
};

const reflected = new WeakMap<object, number>();
const newest = new Map<string, number>();
const connected = new Set<string>();

/** Note that `data` holds its workspace as of `cursor`. */
export function reflect(data: unknown, cursor: number) {
  if (typeof data === "object" && data !== null) reflected.set(data, cursor);
}

/** The pages of a scrolled list, when `data` is one. */
function pagesOf(data: unknown): unknown[] | null {
  if (typeof data !== "object" || data === null || !("pageParams" in data)) return null;
  const pages = (data as { pages?: unknown }).pages;
  return Array.isArray(pages) ? pages : null;
}

/**
 * The point `data` reflects: of a scrolled list, that of its oldest page. Undefined when it was
 * not read from the server, or was changed here since.
 */
export function reflectedBy(data: unknown): number | undefined {
  if (typeof data !== "object" || data === null) return undefined;
  const pages = pagesOf(data);
  if (!pages) return reflected.get(data);
  let oldest: number | undefined;
  for (const page of pages) {
    const at = reflectedBy(page);
    if (at === undefined) return undefined;
    oldest = oldest === undefined ? at : Math.min(oldest, at);
  }
  return oldest;
}

/**
 * TanStack's structural sharing, which keeps the old object when a new answer equals it: the
 * old object then reflects what the new one did.
 */
export function share(old: unknown, next: unknown): unknown {
  const shared: unknown = replaceEqualDeep(old, next);
  const carry = (from: unknown, to: unknown) => {
    const at = typeof from === "object" && from !== null ? reflected.get(from) : undefined;
    if (at !== undefined) reflect(to, at);
  };
  carry(next, shared);
  const from = pagesOf(next);
  const to = pagesOf(shared);
  for (const [at, page] of (from ?? []).entries()) carry(page, to?.[at]);
  return shared;
}

/** The newest point of workspace `ws` heard of, from an answer or an event. */
export const newestOf = (ws: string) => newest.get(ws);

export function heard(ws: string, cursor: number) {
  const before = newest.get(ws);
  if (before === undefined || cursor > before) newest.set(ws, cursor);
}

/** The log of `ws` went back (another copy of the database): what was heard no longer holds. */
export const forget = (ws: string) => newest.delete(ws);

export function watching(ws: string, on: boolean) {
  if (on) connected.add(ws);
  else connected.delete(ws);
}

/**
 * How long a query's answer is current: while the event stream is connected, the reads it covers
 * stay so until an event says otherwise.
 */
export function staleTimeOf(queryKey: readonly unknown[]): number {
  const key = queryKey[0] as { _id?: string; path?: { ws?: string } } | undefined;
  const ws = key?.path?.ws;
  const watched = key?._id ? WATCHED[key._id] : undefined;
  if (!ws || !watched || !connected.has(ws)) return UNWATCHED_MS;
  return watched === "events" ? Number.POSITIVE_INFINITY : CLOCK_MS;
}
