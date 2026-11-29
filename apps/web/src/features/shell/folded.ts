/** Which sidebar sections and team folders are folded, remembered per browser. */
import { useSyncExternalStore } from "react";
import { z } from "zod";

const KEY = "tracklet.sidebar.folded";
const listeners = new Set<() => void>();
let read: { text: string; chosen: ReadonlyMap<string, boolean> } | undefined;

/** What the person opened or closed themselves; everything else follows its default. */
function chosen(): ReadonlyMap<string, boolean> {
  let text = "{}";
  try {
    text = localStorage.getItem(KEY) ?? "{}";
  } catch {
    // Without storage the defaults apply.
  }
  if (read?.text === text) return read.chosen;
  let entries: [string, boolean][] = [];
  try {
    const kept = z
      .union([z.record(z.string(), z.boolean()), z.array(z.string())])
      .parse(JSON.parse(text));
    // A list is what earlier versions kept: the names that were folded.
    entries = Array.isArray(kept) ? kept.map((name) => [name, false]) : Object.entries(kept);
  } catch {
    // An unreadable choice is no choice.
  }
  read = { text, chosen: new Map(entries) };
  return read.chosen;
}

function choose(name: string, open: boolean) {
  const next = new Map(chosen()).set(name, open);
  try {
    localStorage.setItem(KEY, JSON.stringify(Object.fromEntries(next)));
  } catch {
    return;
  }
  for (const listener of listeners) listener();
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

/** Whether `name` is open, and what folds or unfolds it. */
export function useOpen(name: string, byDefault = true) {
  const open = useSyncExternalStore(subscribe, () => chosen().get(name)) ?? byDefault;
  return [open, () => choose(name, !open)] as const;
}
