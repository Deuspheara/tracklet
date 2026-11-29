/**
 * Which issues are in front of you: each screen says so, and the keyboard and the command menu
 * act on what the latest to say it shows.
 */
import { useEffect, useRef, useSyncExternalStore } from "react";
import type { Subject } from "./types";

/** In the order the screens appeared: the latest wins. */
const shown = new Map<symbol, Subject>();
const listeners = new Set<() => void>();

const changed = () => {
  for (const listener of listeners) listener();
};

export function currentSubject(): Subject | null {
  let found: Subject | null = null;
  for (const subject of shown.values()) {
    if (subject.issues.length > 0) found = subject;
  }
  return found;
}

export function useIssueSubject(subject: Subject) {
  const token = useRef<symbol>(undefined);
  token.current ??= Symbol("subject");
  useEffect(() => {
    shown.set(token.current as symbol, subject);
    changed();
  });
  useEffect(
    () => () => {
      shown.delete(token.current as symbol);
      changed();
    },
    [],
  );
}

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
};

export const useSubject = () => useSyncExternalStore(subscribe, currentSubject);
