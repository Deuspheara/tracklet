import type { ComponentProps, ReactNode } from "react";

/**
 * A property button of the new-issue form. Without words it is its icon, and its label says what
 * it sets, on hover too.
 */
export function Chip({
  icon,
  children,
  ...props
}: ComponentProps<"button"> & {
  icon: ReactNode;
}) {
  return (
    <button
      type="button"
      title={children ? undefined : props["aria-label"]}
      {...props}
      className="flex h-7 max-w-48 items-center gap-1.5 rounded-md bg-control px-2.5 font-medium text-fg-secondary hover:text-fg"
    >
      {icon}
      {children && <span className="truncate">{children}</span>}
    </button>
  );
}
