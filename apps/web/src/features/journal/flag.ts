/** Whether this browser shows the journal in place of the old activity list. */
import { useSyncExternalStore } from "react";

const KEY = "tracklet.journal";
const listeners = new Set<() => void>();
let here: boolean | null = null;

export function journalShown(): boolean {
  if (here !== null) return here;
  try {
    return localStorage.getItem(KEY) !== "off";
  } catch {
    // Storage can be blocked; the default then applies.
    return true;
  }
}

export function setJournalShown(shown: boolean) {
  here = shown;
  try {
    localStorage.setItem(KEY, shown ? "on" : "off");
  } catch {
    // Kept for this visit only.
  }
  for (const listener of listeners) listener();
}

export function useJournalShown(): boolean {
  return useSyncExternalStore((listener) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  }, journalShown);
}
