import type { ReactNode } from "react";

/** What a screen shows when there is nothing to show. */
export function EmptyState({
  title,
  children,
  icon,
}: {
  title: string;
  children?: ReactNode;
  icon?: ReactNode;
}) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-2 px-6 text-center">
      {icon && <div className="mb-1 text-fg-quaternary">{icon}</div>}
      <p className="font-medium text-fg">{title}</p>
      {children && <div className="max-w-sm text-fg-tertiary">{children}</div>}
    </div>
  );
}
