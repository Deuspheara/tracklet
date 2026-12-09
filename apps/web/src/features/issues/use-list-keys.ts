/**
 * Keyboard control of an issue list: move, open, look and tick. What changes an issue is bound
 * once for every screen (`issue-commands`).
 */
import { useEffect, useEffectEvent } from "react";
import { tinykeys } from "tinykeys";
import { bindOf, shortcut } from "@/features/commands/keymap";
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
    // Every key of an action: moving has a letter and an arrow.
    const each = (binds: string[], press: (event: KeyboardEvent) => void) =>
      Object.fromEntries(binds.map((bind) => [bind, press]));
    return tinykeys(window, {
      ...each(shortcut("rows", "tracklet::SelectNext").bind, down),
      ...each(shortcut("rows", "tracklet::SelectPrev").bind, up),
      [bindOf("rows", "tracklet::OpenIssue")]: (event) => {
        // Enter on a button or link is that control's own.
        if ((event.target as Element).closest?.("a, button")) return;
        on((k) => k.open())(event);
      },
      [bindOf("rows", "fx::TogglePeek")]: (event) => {
        // Space on a button or a box is that control's own.
        if ((event.target as Element).closest?.("a, button, input")) return;
        on((k) => k.peek())(event);
      },
      [bindOf("rows", "tracklet::ToggleSelect")]: on((k) => k.select()),
      // A board has columns where a list has groups, on the same two keys.
      [bindOf("board", "board::ColumnLeft")]: on((k) =>
        k.across ? k.across(-1, false) : k.fold?.(true),
      ),
      [bindOf("board", "board::ColumnRight")]: on((k) =>
        k.across ? k.across(1, false) : k.fold?.(false),
      ),
      [bindOf("board", "board::MoveCardLeft")]: on((k) => k.across?.(-1, true)),
      [bindOf("board", "board::MoveCardRight")]: on((k) => k.across?.(1, true)),
      [bindOf("listRows", "list::ExtendSelectionDown")]: on((k) => k.extend?.(1)),
      [bindOf("listRows", "list::ExtendSelectionUp")]: on((k) => k.extend?.(-1)),
      [bindOf("allRows", "list::SelectAllIssues")]: on((k) => k.all?.()),
      [bindOf("rows", "tracklet::ClearSelection")]: on((k) => k.clear()),
    });
  }, []);
}
