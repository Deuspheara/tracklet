/** An on/off choice this browser keeps; on until it is turned off. */
import { useSyncExternalStore } from "react";

export function localSwitch(key: string) {
  const listeners = new Set<() => void>();
  let here: boolean | null = null;
  const shown = () => {
    if (here !== null) return here;
    try {
      return localStorage.getItem(key) !== "off";
    } catch {
      // Storage can be blocked; the default then applies.
      return true;
    }
  };
  const set = (on: boolean) => {
    here = on;
    try {
      localStorage.setItem(key, on ? "on" : "off");
    } catch {
      // Kept for this visit only.
    }
    for (const listener of listeners) listener();
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  };
  return { shown, set, useShown: () => useSyncExternalStore(subscribe, shown) };
}
