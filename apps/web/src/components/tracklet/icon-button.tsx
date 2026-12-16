import { cn } from "cn";
import type { ComponentProps, ReactNode } from "react";

/** A 28px ghost button holding one icon. An icon has no name, so `label` is required. */
export function IconButton({
  label,
  children,
  className,
  ...props
}: ComponentProps<"button"> & {
  label: string;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      // Tablets give it a 44px touch (styles/index.css).
      data-icon-button=""
      className={cn(
        "ui-button inline-flex size-7 shrink-0 items-center justify-center rounded-full text-fg-tertiary transition-colors hover:bg-popover-hover hover:text-fg disabled:pointer-events-none disabled:opacity-40",
        className,
      )}
      {...props}
    >
      {children}
    </button>
  );
}
