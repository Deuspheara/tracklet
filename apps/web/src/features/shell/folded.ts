/** Which sidebar sections and team folders are folded, remembered per browser. */
import { useSyncExternalStore } from "react";
import { z } from "zod";

const KEY = "tracklet.sidebar.folded";
const listeners = new Set<() => void>();
let read: { text: string; folded: ReadonlySet<string> } | undefined;

function folded(): ReadonlySet<string> {
  let text = "[]";
  try {
    text = localStorage.getItem(KEY) ?? "[]";
  } catch {
    // Without storage everything starts open.
  }
  if (read?.text === text) return read.folded;
  let names: string[] = [];
  try {
    names = z.array(z.string()).parse(JSON.parse(text));
  } catch {
    // An unreadable list folds nothing.
  }
  read = { text, folded: new Set(names) };
  return read.folded;
}

function toggle(name: string) {
  const next = new Set(folded());
  if (!next.delete(name)) next.add(name);
  try {
    localStorage.setItem(KEY, JSON.stringify([...next]));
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
export function useOpen(name: string) {
  const open = !useSyncExternalStore(subscribe, folded).has(name);
  return [open, () => toggle(name)] as const;
}
