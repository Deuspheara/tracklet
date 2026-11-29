/** What the screen on show can be told to do, said by the screen itself. */
import { useEffect, useRef, useSyncExternalStore } from "react";
import type { Command } from "./types";

const shown = new Map<symbol, Command[]>();
const listeners = new Set<() => void>();
let all: Command[] = [];

function changed() {
  // The latest screen to speak comes first, and so wins a key.
  all = [...shown.values()].reverse().flat();
  for (const listener of listeners) listener();
}

/** What a listener could tell apart: not which closure runs. */
const said = (commands: Command[]) =>
  commands.map((c) => `${c.id}\t${c.label}\t${c.bind?.join(",")}`).join("\n");

export function useScreenCommands(commands: Command[]) {
  const token = useRef<symbol>(undefined);
  token.current ??= Symbol("screen");
  useEffect(() => {
    const key = token.current as symbol;
    const before = shown.get(key);
    // The closures are kept current; the others are told only of a change they can see.
    if (before && said(before) === said(commands)) {
      before.splice(0, before.length, ...commands);
      return;
    }
    shown.set(key, [...commands]);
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

/** `all` is rebuilt on changes; closures within it follow their screen. */
export const screenCommands = () => [...shown.values()].reverse().flat();
export const useShownCommands = () => useSyncExternalStore(subscribe, () => all);
