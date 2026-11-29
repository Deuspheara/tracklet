/** How wide the sidebar is, remembered per browser, within the desktop's limits. */
import { useState } from "react";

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
