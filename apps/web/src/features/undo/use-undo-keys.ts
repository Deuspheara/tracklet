/** ⌘Z and ⇧⌘Z, where nothing is being written: a text has its own undo. */
import { useEffect, useEffectEvent } from "react";
import { tinykeys } from "tinykeys";
import { isDialogOpen, isTyping } from "@/lib/keyboard";
import { useUndo } from "./use-undo";

export function useUndoKeys() {
  const { undo, redo } = useUndo();
  const press = useEffectEvent((event: KeyboardEvent, back: boolean) => {
    if (isTyping(event.target) || isDialogOpen()) return;
    event.preventDefault();
    if (back) undo();
    else redo();
  });
  useEffect(() => {
    const again = (event: KeyboardEvent) => press(event, false);
    return tinykeys(window, {
      "$mod+KeyZ": (event) => press(event, true),
      "$mod+Shift+KeyZ": again,
      "Control+KeyY": again,
    });
  }, []);
}
