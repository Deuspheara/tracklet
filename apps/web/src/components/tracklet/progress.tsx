/** A short bar with the share that is done. */
export function ProgressBar({
  percent,
  bare = false,
}: {
  percent: number;
  /** Without the figure, which is said beside it some other way. */
  bare?: boolean;
}) {
  return (
    <span className="flex items-center gap-2">
      <span className="h-1 w-14 overflow-hidden rounded-full bg-popover-hover" aria-hidden>
        <span className="block h-full bg-brand" style={{ width: `${percent}%` }} />
      </span>
      {!bare && <span className="w-10 text-fg-secondary">{percent}%</span>}
    </span>
  );
}

/** The same as a ring, for a page about one thing. */
export function ProgressRing({ percent }: { percent: number }) {
  const radius = 26;
  const round = 2 * Math.PI * radius;
  return (
    <svg width="64" height="64" viewBox="0 0 64 64" className="-rotate-90" aria-hidden>
      <circle
        cx="32"
        cy="32"
        r={radius}
        fill="none"
        strokeWidth="6"
        className="stroke-popover-hover"
      />
      <circle
        cx="32"
        cy="32"
        r={radius}
        fill="none"
        strokeWidth="6"
        strokeDasharray={`${(round * percent) / 100} ${round}`}
        className="stroke-brand"
      />
    </svg>
  );
}
