/**
 * Says which issue is open: on opening and leaving it, when someone writes in it, to whoever
 * arrives on it, and now and then in between while it is looked at.
 */
import { useCallback, useEffect, useRef } from "react";
import { announcePresence } from "@/api/generated";
import { useWorkspace } from "@/features/workspace/context";
import { onArrival, onListening } from "./store";

/** Well within the time an announcement stands (`TTL_MS`). */
const BEAT_MS = 20_000;
/** Writing is over after this long without a key. */
const PAUSE_MS = 3000;

export function useAnnounce(issueId: string) {
  const { id: ws } = useWorkspace();
  const pause = useRef<ReturnType<typeof setTimeout>>(undefined);
  const say = useCallback(
    (issue: string | null) => {
      const typing = issue !== null && pause.current !== undefined;
      // Nobody is told of a failure: the next beat says it again. Leaving is said even as the
      // page closes: what is not unsaid stands for a long while.
      void announcePresence({
        path: { ws },
        body: { issue_id: issue, typing },
        keepalive: issue === null,
      }).catch(() => {});
    },
    [ws],
  );

  useEffect(() => {
    const visible = () => document.visibilityState === "visible";
    const beat = () => visible() && say(issueId);
    const seen = () => say(visible() ? issueId : null);
    // Those already here answer the first announcement at once, so it waits until the answers
    // can be heard: on a page just loaded the stream is still starting.
    const unopened = onListening(ws, beat);
    const timer = setInterval(beat, BEAT_MS);
    document.addEventListener("visibilitychange", seen);
    // Who has just arrived would not hear of this viewer before the next beat.
    const unheard = onArrival((there, issue) => there === ws && issue === issueId && beat());
    return () => {
      unheard();
      unopened();
      clearInterval(timer);
      clearTimeout(pause.current);
      pause.current = undefined;
      document.removeEventListener("visibilitychange", seen);
      say(null);
    };
  }, [ws, issueId, say]);

  /** Call on every change to a text. */
  return () => {
    const started = pause.current === undefined;
    clearTimeout(pause.current);
    pause.current = setTimeout(() => {
      pause.current = undefined;
      say(issueId);
    }, PAUSE_MS);
    if (started) say(issueId);
  };
}
