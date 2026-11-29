import { cn } from "cn";
import type { ReactNode } from "react";

/** A row chip (label, project, due date): 24px high, one hairline, 12px meta text. */
export function Pill({
  lead,
  children,
  className,
  title,
}: {
  lead?: ReactNode;
  children: ReactNode;
  className?: string;
  title?: string;
}) {
  return (
    <span
      title={title}
      className={cn(
        "inline-flex h-6 min-w-0 items-center gap-1.5 rounded-full border border-subtle px-2 text-xs text-fg-meta",
        className,
      )}
    >
      {lead}
      <span className="truncate">{children}</span>
    </span>
  );
}

/** The coloured dot of a label. */
export function Dot({ color, size = 8 }: { color: string; size?: number }) {
  return (
    <span
      aria-hidden
      className="inline-block shrink-0 rounded-full"
      style={{ width: size, height: size, background: color }}
    />
  );
}
