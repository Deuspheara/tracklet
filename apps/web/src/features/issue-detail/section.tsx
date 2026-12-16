import { ChevronDown } from "lucide-react";
import { type ReactNode, useState } from "react";

/** A titled list under an issue's text, folded at will, with one button of its own. */
export function Section({
  title,
  count,
  action,
  flush,
  children,
}: {
  title: string;
  count?: { done: number; total: number };
  action?: ReactNode;
  /** Rows as wide as the heading, not reaching past it. */
  flush?: boolean;
  children: ReactNode;
}) {
  const [folded, setFolded] = useState(false);
  return (
    <section aria-label={title} className="mt-3">
      <div className="flex h-9 items-center justify-between gap-2 border-b border-subtle px-2">
        <h2 className="min-w-0 font-medium text-fg-tertiary">
          <button
            type="button"
            aria-expanded={!folded}
            onClick={() => setFolded(!folded)}
            className="flex items-center gap-2"
          >
            <ChevronDown size={12} className={folded ? "-rotate-90" : undefined} aria-hidden />
            {title}
            {count && (
              <>
                <svg width="14" height="14" viewBox="0 0 14 14" className="-rotate-90" aria-hidden>
                  <circle
                    cx="7"
                    cy="7"
                    r="5.5"
                    fill="none"
                    strokeWidth="2"
                    className="stroke-fg-quaternary/50"
                  />
                  <circle
                    cx="7"
                    cy="7"
                    r="5.5"
                    fill="none"
                    strokeWidth="2"
                    pathLength={count.total}
                    strokeDasharray={`${count.done} ${count.total}`}
                    className="stroke-brand"
                  />
                </svg>
                <span className="tabular-nums">
                  {count.done}/{count.total}
                </span>
              </>
            )}
          </button>
        </h2>
        {action}
      </div>
      <div className={folded ? "hidden" : flush ? "mt-1" : "-mx-2 mt-1"}>{children}</div>
    </section>
  );
}
