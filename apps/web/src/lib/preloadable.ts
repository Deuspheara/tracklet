/**
 * A component fetched apart from the first screen. Once its code is here it renders directly:
 * going through `lazy` again would suspend for a moment, and React holds a fallback on screen
 * for 300ms once shown, which reads as a stutter.
 */
import { type ComponentType, lazy, useEffect, useMemo } from "react";

export function preloadable<P extends object>(load: () => Promise<ComponentType<P>>) {
  let ready: ComponentType<P> | undefined;
  const fetch = async () => {
    ready = await load();
    return ready;
  };
  const preload = () => {
    const later = window.requestIdleCallback ?? ((run: () => void) => window.setTimeout(run, 2000));
    later(() => void fetch().catch(() => {}));
  };
  return {
    preload,
    usePreload: () => useEffect(preload, []),
    /**
     * Picked anew only for a new `attempt` (a failed `lazy` stays failed) or a new `showing`, so that
     * what is on screen is never swapped, and remounted, under someone typing in it.
     */
    useComponent: (attempt: number, showing?: unknown): ComponentType<P> =>
      // biome-ignore lint/correctness/useExhaustiveDependencies: a new attempt is the point
      useMemo(() => ready ?? lazy(() => fetch().then((c) => ({ default: c }))), [attempt, showing]),
  };
}
