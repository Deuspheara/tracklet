import { useSyncExternalStore } from "react";

const QUERY = "(max-width: 767px)";

/** A phone-sized window. */
export function useNarrow(): boolean {
  return useSyncExternalStore(
    (changed) => {
      const media = window.matchMedia?.(QUERY);
      media?.addEventListener("change", changed);
      return () => media?.removeEventListener("change", changed);
    },
    () => window.matchMedia?.(QUERY).matches ?? false,
  );
}
