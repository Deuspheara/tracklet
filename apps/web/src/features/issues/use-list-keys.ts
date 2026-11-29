/**
 * Keyboard control of an issue list: move, open, look and tick. What changes an issue is bound
 * once for every screen (`issue-commands`).
 */
import { useEffect, useEffectEvent } from "react";
import { tinykeys } from "tinykeys";
import { isDialogOpen, isSecondKey, isTyping } from "@/lib/keyboard";

export interface ListKeys {
  move(step: 1 | -1): void;
  open(): void;
  /** Look at the current row, or stop looking. */
  peek(): void;
  /** Tick or untick the current row. */
  select(): void;
  clear(): void;
  /** Fold or unfold the group of the current row, where there are groups. */
  fold?(folded: boolean): void;
  /** Where there are columns: move to the one beside, or carry the card there. */
  across?(step: 1 | -1, carry: boolean): void;
  /** Tick on from the current row. */
  extend?(step: 1 | -1): void;
  /** Tick every row loaded. */
  all?(): void;
}

export function useListKeys(keys: ListKeys) {
  const run = useEffectEvent((event: KeyboardEvent, action: (k: ListKeys) => void) => {
    if (isTyping(event.target) || isDialogOpen() || isSecondKey(event)) return;
    event.preventDefault();
    action(keys);
  });
  useEffect(() => {
    const on = (action: (k: ListKeys) => void) => (event: KeyboardEvent) => run(event, action);
    const down = on((k) => k.move(1));
    const up = on((k) => k.move(-1));
    return tinykeys(window, {
      j: down,
      ArrowDown: down,
      k: up,
      ArrowUp: up,
      // biome-ignore lint/correctness/noComponentHookFactories: a key name, not a component
      Enter: (event) => {
        // Enter on a button or link is that control's own.
        if ((event.target as Element).closest?.("a, button")) return;
        on((k) => k.open())(event);
      },
      // biome-ignore lint/correctness/noComponentHookFactories: a key name, not a component
      Space: (event) => {
        // Space on a button or a box is that control's own.
        if ((event.target as Element).closest?.("a, button, input")) return;
        on((k) => k.peek())(event);
      },
      x: on((k) => k.select()),
      ArrowLeft: on((k) => (k.across ? k.across(-1, false) : k.fold?.(true))),
      ArrowRight: on((k) => (k.across ? k.across(1, false) : k.fold?.(false))),
      "Shift+ArrowLeft": on((k) => k.across?.(-1, true)),
      "Shift+ArrowRight": on((k) => k.across?.(1, true)),
      "Shift+ArrowDown": on((k) => k.extend?.(1)),
      "Shift+ArrowUp": on((k) => k.extend?.(-1)),
      "$mod+KeyA": on((k) => k.all?.()),
      Escape: on((k) => k.clear()),
    });
  }, []);
}
