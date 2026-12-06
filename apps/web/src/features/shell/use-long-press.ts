/**
 * A finger held still on something for half a second: what a right click is to a mouse. The click
 * that follows the press is swallowed, so the row it is on does not open as well.
 */
import { type PointerEvent, useRef } from "react";

const HOLD_MS = 500;
/** How far the finger may drift, in pixels, before it is a scroll and not a press. */
const SLOP = 8;

export function useLongPress(onPress: () => void, enabled = true) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const start = useRef<{ x: number; y: number }>(undefined);
  const fired = useRef(false);
  const stop = () => {
    clearTimeout(timer.current);
    start.current = undefined;
  };
  if (!enabled) return { handlers: {}, swallowClick: () => false };
  return {
    handlers: {
      onPointerDown: (e: PointerEvent) => {
        fired.current = false;
        if (e.pointerType !== "touch") return;
        start.current = { x: e.clientX, y: e.clientY };
        timer.current = setTimeout(() => {
          fired.current = true;
          onPress();
        }, HOLD_MS);
      },
      onPointerMove: (e: PointerEvent) => {
        const from = start.current;
        if (from && Math.hypot(e.clientX - from.x, e.clientY - from.y) > SLOP) stop();
      },
      onPointerUp: stop,
      onPointerCancel: stop,
      // The browser's own menu would cover ours.
      onContextMenu: (e: { preventDefault(): void }) => {
        if (fired.current) e.preventDefault();
      },
    },
    /** Whether the click now arriving ends a long press, and must do nothing. */
    swallowClick: () => {
      const was = fired.current;
      fired.current = false;
      return was;
    },
  };
}
