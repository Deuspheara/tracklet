import type { ReactNode } from "react";

/** A keycap. */
export function Kbd({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex h-5 min-w-5 items-center justify-center rounded-sm border border-strong px-1 font-sans text-micro text-fg-tertiary">
      {children}
    </kbd>
  );
}
