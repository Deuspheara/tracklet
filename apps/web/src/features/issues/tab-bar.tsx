/**
 * The bar under a page header: the views of the page on the left ("All issues", "Active",
 * "Backlog"), and what changes the list on the right.
 */
import { Link, type LinkProps } from "@tanstack/react-router";
import type { ReactNode } from "react";

export interface Tab {
  label: string;
  icon: ReactNode;
  selected: boolean;
  link: LinkProps;
}

export function TabBar({ tabs, tools }: { tabs?: Tab[]; tools?: ReactNode }) {
  return (
    <div className="flex h-(--size-filterbar-h) shrink-0 items-center gap-3 pr-3 pl-5 max-sm:pl-2">
      <div className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
        {tabs?.map((tab) => (
          <Link
            key={tab.label}
            {...tab.link}
            aria-current={tab.selected ? "page" : undefined}
            className="ui-button flex h-7 shrink-0 items-center gap-1.5 rounded-full border border-strong px-3 font-medium text-fg-tertiary text-xs hover:bg-row-hover hover:text-fg aria-[current=page]:border-transparent aria-[current=page]:bg-control-active aria-[current=page]:text-fg"
          >
            {tab.icon}
            {tab.label}
          </Link>
        ))}
      </div>
      {tools && (
        <div className="flex shrink-0 items-center gap-1.5 [&_[data-icon-button]]:border [&_[data-icon-button]]:border-strong">
          {tools}
        </div>
      )}
    </div>
  );
}
