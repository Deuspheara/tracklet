/** The row of view tabs under a page header ("All issues", "Active", "Backlog"). */
import { Link, type LinkProps } from "@tanstack/react-router";
import type { ReactNode } from "react";

export interface Tab {
  label: string;
  icon: ReactNode;
  selected: boolean;
  link: LinkProps;
}

export function TabBar({ tabs }: { tabs: Tab[] }) {
  return (
    <div className="flex h-(--size-filterbar-h) shrink-0 items-center gap-2 overflow-x-auto border-b border-subtle pr-3.5 pl-(--size-row-pad-l) max-sm:pl-3">
      {tabs.map((tab) => (
        <Link
          key={tab.label}
          {...tab.link}
          aria-current={tab.selected ? "page" : undefined}
          className="flex h-[23px] shrink-0 items-center gap-1.5 rounded-md border border-subtle px-2 font-medium text-fg-secondary text-xs hover:bg-popover-hover aria-[current=page]:border-transparent aria-[current=page]:bg-control-active aria-[current=page]:text-fg"
        >
          {tab.icon}
          {tab.label}
        </Link>
      ))}
    </div>
  );
}
