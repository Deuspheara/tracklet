/**
 * Who else is where, as last heard on the event stream. Nothing is stored: someone not heard from
 * for a while is gone.
 */
import type { PresenceEvent } from "@/api/generated";

/** How long one announcement stands without another: the desktop's, past two beats. */
export const TTL_MS = 45_000;
/** How long "is typing" stands after the announcement that said it. */
export const TYPING_MS = 8000;

export interface Viewer {
  userId: string;
  typing: boolean;
}

interface Heard extends Viewer {
  ws: string;
  issueId: string;
  expiry: ReturnType<typeof setTimeout>;
  quiet?: ReturnType<typeof setTimeout>;
}

const heard = new Map<string, Heard>();
const listeners = new Set<() => void>();
const arrivals = new Set<(ws: string, issueId: string) => void>();
/** The workspaces whose event stream is being heard, and who waits for one to be. */
const streams = new Set<string>();
const openings = new Set<(ws: string) => void>();
const NOBODY: Viewer[] = [];
/** The viewers of each issue asked about, rebuilt only when something changes. */
let known = new Map<string, Viewer[]>();

function changed() {
  known = new Map();
  for (const listener of listeners) listener();
}

function forget(key: string) {
  const old = heard.get(key);
  if (!old) return false;
  clearTimeout(old.expiry);
  clearTimeout(old.quiet);
  return heard.delete(key);
}

export function hear(ws: string, event: PresenceEvent) {
  // One person is in one place: what they say last replaces what they said before.
  const key = `${ws}:${event.user_id}`;
  const before = heard.get(key)?.issueId;
  const had = forget(key);
  if (event.issue_id) {
    const here: Heard = {
      ws,
      userId: event.user_id,
      issueId: event.issue_id,
      typing: event.typing,
      expiry: setTimeout(() => forget(key) && changed(), TTL_MS),
    };
    if (event.typing) {
      here.quiet = setTimeout(() => {
        here.typing = false;
        changed();
      }, TYPING_MS);
    }
    heard.set(key, here);
  }
  if (had || event.issue_id) changed();
  if (event.issue_id && event.issue_id !== before) {
    for (const listener of arrivals) listener(ws, event.issue_id);
  }
}

/** The event stream of `ws` started or stopped. */
export function listening(ws: string, on: boolean) {
  if (!on) {
    streams.delete(ws);
    return;
  }
  streams.add(ws);
  for (const listener of openings) listener(ws);
}

/** Do `then` now if the others of `ws` can be heard, and each time its stream starts. */
export function onListening(ws: string, then: () => void) {
  const listener = (there: string) => there === ws && then();
  openings.add(listener);
  if (streams.has(ws)) then();
  return () => {
    openings.delete(listener);
  };
}

/** Hear of someone not known to be on an issue who now is. */
export function onArrival(listener: (ws: string, issueId: string) => void) {
  arrivals.add(listener);
  return () => {
    arrivals.delete(listener);
  };
}

export function viewersOf(ws: string, issueId: string): Viewer[] {
  const key = `${ws}:${issueId}`;
  let found = known.get(key);
  if (!found) {
    const here = [...heard.values()]
      .filter((h) => h.ws === ws && h.issueId === issueId)
      .map(({ userId, typing }) => ({ userId, typing }))
      .sort((a, b) => a.userId.localeCompare(b.userId));
    found = here.length ? here : NOBODY;
    known.set(key, found);
  }
  return found;
}

export function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
