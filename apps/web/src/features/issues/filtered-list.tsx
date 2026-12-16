/**
 * A list or board with its filter and display bar. The filter lives in the address, so a link
 * keeps it; so do the display options, which are also remembered.
 */

import { useNavigate, useSearch } from "@tanstack/react-router";
import {
  BarChart3,
  Download,
  Layers,
  LayoutGrid,
  List,
  ListFilter,
  SlidersHorizontal,
  X,
} from "lucide-react";
import { type ReactNode, useState } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { shortcut } from "@/features/commands/keymap";
import { useScreenCommands } from "@/features/commands/store";
import { exportHref } from "@/features/insights/export";
import { InsightsPanel } from "@/features/insights/insights-panel";
import { SaveView } from "@/features/views/save-view";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { today } from "@/lib/dates";
import { IssueBoard } from "./board/issue-board";
import { DisplayPopover, TOOL } from "./display/display-popover";
import { serverDisplay } from "./display/model";
import { useListDisplay } from "./display/use-display";
import { FilterBar, FilterButton } from "./filter/filter-bar";
import { emptyFilter, type Filter, isEmpty, parseFilter } from "./filter/model";
import { IssueList } from "./issue-list";
import type { IssueFilters } from "./queries";
import { type Tab, TabBar } from "./tab-bar";

export function FilteredIssueList({
  base,
  empty,
  teamId,
  saved,
  actions,
  tabs,
  savable = false,
}: {
  /** The views of the page, listed at the start of the bar. */
  tabs?: Tab[];
  /** Whether what is filtered can be saved as a view. */
  savable?: boolean;
  /** What the screen itself filters on. */
  base: IssueFilters;
  empty: string;
  /** The team of the list, when it has one. */
  teamId?: string;
  /** The filter of the saved view shown: what applies until it is changed. */
  saved?: Filter;
  /** Buttons beside the filter, such as "Save view". */
  actions?: ReactNode;
}) {
  const navigate = useNavigate();
  const { id: ws } = useWorkspace();
  const [insights, setInsights] = useState(false);
  /** The menu or dialog of the bar that is open. */
  const [popup, setPopup] = useState<"filter" | "display" | "save" | null>(null);
  const popping = (name: typeof popup) => (open: boolean) => setPopup(open ? name : null);
  const search = useSearch({ strict: false }) as { filter?: unknown };
  const { display, change } = useListDisplay(teamId);
  const filter =
    search.filter === undefined ? (saved ?? emptyFilter()) : parseFilter(search.filter);
  const show = (next: Filter) =>
    void navigate({
      to: ".",
      search: (current: Record<string, unknown>) => ({
        ...current,
        // An emptied filter leaves the address, unless a group is still being filled, or the
        // address must say that a view's filter was cleared.
        filter: saved || next.clauses.length || next.groups.length ? next : undefined,
      }),
      replace: true,
    });
  const filters: IssueFilters = {
    ...base,
    filter: isEmpty(filter) ? undefined : JSON.stringify(filter),
    display: serverDisplay(display),
    today: today(),
  };
  const filtered = !isEmpty(filter);
  const download = () => {
    const link = document.createElement("a");
    link.href = exportHref(ws, filters);
    link.download = "";
    link.click();
  };
  useScreenCommands([
    {
      id: "filter",
      label: t("list.filterCmd"),
      icon: ListFilter,
      ...shortcut("list", "fx::OpenFilter"),
      run: () => setPopup("filter"),
    },
    {
      id: "display",
      label: t("list.displayCmd"),
      icon: SlidersHorizontal,
      ...shortcut("list", "fx::OpenDisplay"),
      run: () => setPopup("display"),
    },
    ...(filtered
      ? [
          {
            id: "clear-filters",
            label: t("list.clearFilters"),
            icon: X,
            ...shortcut("list", "fx::ClearFilters"),
            run: () => show(emptyFilter()),
          },
        ]
      : []),
    ...(filtered && savable
      ? [
          {
            id: "save-view",
            label: t("list.saveView"),
            icon: Layers,
            run: () => setPopup("save"),
          },
        ]
      : []),
    {
      id: "layout",
      label: display.board ? t("list.asList") : t("list.asBoard"),
      icon: display.board ? List : LayoutGrid,
      ...shortcut("list", "tracklet::ToggleListBoard"),
      run: () => change({ board: !display.board }),
    },
    {
      id: "insights",
      label: insights ? t("list.hideInsights") : t("list.showInsights"),
      icon: BarChart3,
      ...shortcut("app", "insights::ToggleInsights"),
      run: () => setInsights(!insights),
    },
    { id: "export", label: t("list.exportView"), icon: Download, run: download },
  ]);

  return (
    <>
      <TabBar
        tabs={tabs}
        tools={
          <>
            {actions}
            <FilterButton
              filter={filter}
              teamId={teamId}
              onChange={show}
              asked={{ open: popup === "filter", close: () => setPopup(null) }}
            />
            <a
              href={exportHref(ws, filters)}
              download
              aria-label={t("cmd.export")}
              title={t("cmd.export")}
              data-icon-button=""
              className={`${TOOL} max-sm:hidden`}
            >
              <Download size={15} />
            </a>
            <IconButton
              label={t("list.insights")}
              aria-pressed={insights}
              className="rounded-full aria-pressed:bg-control-active"
              onClick={() => setInsights(!insights)}
            >
              <BarChart3 size={15} />
            </IconButton>
            <DisplayPopover
              teamId={teamId}
              open={popup === "display"}
              onOpenChange={popping("display")}
            />
          </>
        }
      />
      {filtered && (
        <div className="flex shrink-0 flex-wrap items-center gap-1.5 border-b border-subtle pt-0.5 pr-3 pb-2 pl-5 max-sm:pl-2">
          <FilterBar filter={filter} teamId={teamId} onChange={show} />
          {savable && (
            <SaveView teamId={teamId} open={popup === "save"} onOpenChange={popping("save")} />
          )}
        </div>
      )}
      <div className="relative flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
          {display.board ? (
            <IssueBoard teamId={teamId} filters={filters} display={display} />
          ) : (
            <IssueList filters={filters} display={display} empty={empty} teamId={teamId} />
          )}
        </div>
        {insights && <InsightsPanel filters={filters} onClose={() => setInsights(false)} />}
      </div>
    </>
  );
}
