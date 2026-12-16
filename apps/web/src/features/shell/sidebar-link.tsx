import { Link, type LinkProps } from "@tanstack/react-router";
import type { ReactNode } from "react";

/** One 28px row of the sidebar. */
export function SidebarLink({
  icon,
  label,
  badge,
  indent = false,
  ...link
}: LinkProps & {
  icon: ReactNode;
  label: string;
  badge?: number;
  indent?: boolean;
}) {
  return (
    <Link
      {...link}
      activeOptions={{ includeSearch: false, ...link.activeOptions }}
      className={`group transition-none mx-3.5 mb-px flex h-(--size-sidebar-item-h) shrink-0 items-center gap-2 rounded-(--radius-item) pr-1.5 text-fg-secondary hover:bg-row-hover data-[status=active]:bg-sidebar-active data-[status=active]:text-fg ${indent ? "pl-5" : "pl-1.5"}`}
    >
      <span className="flex size-4 items-center justify-center text-fg-meta group-data-[status=active]:text-fg">
        {icon}
      </span>
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {badge ? (
        <span className="flex h-[18px] min-w-[18px] items-center justify-center rounded-md bg-control px-1 text-xs text-fg">
          {badge}
        </span>
      ) : null}
    </Link>
  );
}
