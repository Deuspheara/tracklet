/** The building blocks of the properties rail. */
import type { ComponentProps, ReactNode } from "react";

/** A property's button: its value, or in grey what setting it would do. */
export function Value({
  icon,
  empty = false,
  children,
  ...props
}: ComponentProps<"button"> & {
  icon: ReactNode;
  empty?: boolean;
}) {
  return (
    <button
      type="button"
      {...props}
      className={`-mx-2 flex min-h-8 items-center gap-2.5 rounded-md px-2 text-left font-medium hover:bg-popover-hover ${empty ? "text-fg-tertiary" : "text-fg"}`}
    >
      {icon}
      <span className="truncate">{children}</span>
    </button>
  );
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="mt-5 flex flex-col">
      <h3 className="mb-1 text-xs font-medium text-fg-tertiary">{title}</h3>
      {children}
    </div>
  );
}
