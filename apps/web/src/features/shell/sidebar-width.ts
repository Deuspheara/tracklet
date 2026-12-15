/** How wide the sidebar is, remembered per browser, within the desktop's limits. */
import { useCallback, useState } from "react";

export const SIDEBAR_MIN = 200;
export const SIDEBAR_MAX = 360;
export const SIDEBAR_DEFAULT = 244;
const KEY = "tracklet.sidebar";

export const clampWidth = (width: number) =>
  Math.round(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, width)));

export function storedWidth(): number {
  try {
    const width = Number(localStorage.getItem(KEY) ?? Number.NaN);
    return Number.isFinite(width) ? clampWidth(width) : SIDEBAR_DEFAULT;
  } catch {
    // Storage can be blocked; the default then applies.
    return SIDEBAR_DEFAULT;
  }
}

export function useSidebarWidth() {
  const [width, setWidth] = useState(storedWidth);
  const resize = (next: number) => {
    const kept = clampWidth(next);
    setWidth(kept);
    try {
      localStorage.setItem(KEY, String(kept));
    } catch {
      // Kept for this visit only.
    }
  };
  return [width, resize] as const;
}

const OPEN_KEY = "tracklet.sidebar.open";

/** Whether the desktop sidebar is open or folded to its rail, remembered per browser. */
export function useSidebarOpen() {
  const [open, setOpen] = useState(() => {
    try {
      return localStorage.getItem(OPEN_KEY) !== "0";
    } catch {
      return true;
    }
  });
  const toggle = useCallback(
    () =>
      setOpen((was) => {
        try {
          localStorage.setItem(OPEN_KEY, was ? "0" : "1");
        } catch {
          // Kept for this visit only.
        }
        return !was;
      }),
    [],
  );
  return [open, toggle] as const;
}
