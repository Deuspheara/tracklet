/** The "open…" list asked for: which kind of page to go to. */
import { useSyncExternalStore } from "react";

export type SwitchKind = "project" | "cycle" | "view" | "initiative" | "workspace";

let now: SwitchKind | null = null;
const listeners = new Set<() => void>();

export function openSwitcher(kind: SwitchKind | null) {
  now = kind;
  for (const listener of listeners) listener();
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

export const useSwitching = () => useSyncExternalStore(subscribe, () => now);
