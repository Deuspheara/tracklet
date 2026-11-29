/** The choice being made in the middle of the window, asked for by a key or the command menu. */
import { useSyncExternalStore } from "react";
import type { IssueSummary } from "@/api/generated";
import type { Pick } from "./types";

export interface Picking {
  pick: Pick;
  issues: IssueSummary[];
}

let now: Picking | null = null;
const listeners = new Set<() => void>();

export function setPicking(next: Picking | null) {
  now = next;
  for (const listener of listeners) listener();
}

export const openPick = (pick: Pick, issues: IssueSummary[]) => setPicking({ pick, issues });

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

export const usePicking = () => useSyncExternalStore(subscribe, () => now);
