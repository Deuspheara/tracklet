/**
 * A grouped, virtualised issue list that loads more as it is scrolled. Screens give it filters;
 * it owns the cursor, folded groups and the open picker.
 */

import { useNavigate } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { memo, useEffect, useMemo, useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";
import { Skeleton } from "@/components/ui/skeleton";
import { rememberOrder } from "@/features/commands/siblings";
import { useIssueSubject } from "@/features/issue-commands/subject";
import { PeekPanel } from "@/features/peek/peek-panel";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { useStable } from "@/lib/use-stable";
import { BulkBar } from "./bulk-bar";
import { type Display, partsOf } from "./display/model";
import { draftFor } from "./draft-for";
import { GroupHeader } from "./group-header";
import { newHeading } from "./heading";
import { IssueMenu } from "./issue-menu";
import { useIssueOpener } from "./issue-opener";
import { IssueRow, isRowMenu, type RowMenu } from "./issue-row";
import { useUpdateIssue } from "./mutations";
import { type IssueFilters, useIssueList } from "./queries";
import { buildRows, moveCursor } from "./rows";
import { extend, type Selection, stretch, toggle as toggleSelected } from "./selection";
import { useListKeys } from "./use-list-keys";

const GROUP_H = 36.6;
const ROW_H = 44;
/** Rows left below the view when the next page is asked for. */
const LOAD_AHEAD = 30;

export function IssueList({
  filters,
  display,
  empty,
  teamId,
}: {
  filters: IssueFilters;
  display: Display;
  /** What to say when nothing matches. */
  empty: string;
  /** The team of the list, for the "new issue" button of a group. */
  teamId?: string;
}) {
  // The virtualiser changes in place, which the compiler's memoising would miss.
  "use no memo";
  const { slug, lookups } = useWorkspace();
  const { createIssue } = useShell();
  const navigate = useNavigate();
  const opener = useIssueOpener();
  const update = useUpdateIssue();
  const list = useIssueList(filters);
  const [collapsed, setCollapsed] = useState<ReadonlySet<string>>(new Set());
  const [cursor, setCursor] = useState<string | null>(null);
  const [menu, setMenu] = useState<{ issue: string; menu: RowMenu } | null>(null);
  const [peeking, setPeeking] = useState(false);
  const [selected, setSelected] = useState<Selection>(new Set());
  const scroller = useRef<HTMLDivElement>(null);
  const grouping = display.grouping;
  const parts = partsOf(display);
  const { nested, show_empty_groups } = display;
  const rows = useMemo(
    () =>
      buildRows({
        groups: list.groups,
        issues: list.issues,
        layout: { grouping, parts, nested, empty: show_empty_groups },
        states: lookups.states,
        collapsed,
        heading: (by, key, issue) => newHeading(lookups, by, key, issue),
      }),
    [list.groups, list.issues, grouping, parts, nested, show_empty_groups, lookups, collapsed],
  );

  // The look follows the cursor.
  const peeked = peeking ? list.issues.find((i) => i.id === cursor) : undefined;
  const ticked = useMemo(
    () => list.issues.filter((i) => selected.has(i.id)),
    [list.issues, selected],
  );
  const check = (id: string, range: boolean) => {
    const order = rows.flatMap((r) => (r.kind === "issue" ? [r.key] : []));
    setSelected(range ? extend(selected, order, cursor, id) : toggleSelected(selected, id));
    setCursor(id);
  };

  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (i) => (rows[i]?.kind === "group" ? GROUP_H : ROW_H),
    getItemKey: (i) => rows[i]?.key ?? i,
    overscan: 12,
  });
  const visible = virtual.getVirtualItems();
  const lastVisible = visible.at(-1)?.index ?? 0;

  const { loadMore, hasMore } = list;
  useEffect(() => {
    if (hasMore && lastVisible >= rows.length - LOAD_AHEAD) loadMore();
  });

  // An issue opened from here is stepped through in this order.
  useEffect(() => {
    const shown = rows.flatMap((r) => (r.kind === "issue" ? [r.issue.identifier] : []));
    if (shown.length > 0) rememberOrder([...new Set(shown)]);
  }, [rows]);
  const current = list.issues.find((i) => i.id === cursor);
  // Keys and the command menu act on the ticked issues, else on the one under the cursor.
  useIssueSubject({
    issues: ticked.length ? ticked : current ? [current] : [],
    place: "list",
    // A single issue's menus open beside its row.
    inline: (pick) => {
      if (ticked.length || !cursor || !isRowMenu(pick)) return false;
      setMenu({ issue: cursor, menu: pick });
      return true;
    },
  });
  /** The group last folded from the keyboard, for the key that unfolds it again. */
  const folded = useRef<string>(undefined);
  const moveTo = (next: string | null) => {
    setCursor(next);
    const at = rows.findIndex((r) => r.key === next);
    if (at >= 0) virtual.scrollToIndex(at, { align: "auto" });
  };
  useListKeys({
    move: (step) => moveTo(moveCursor(rows, cursor, step)),
    fold: (shut) => {
      const at = rows.findIndex((r) => r.key === cursor);
      const above = rows.slice(0, at + 1).findLast((r) => r.kind === "group");
      const key = shut ? above?.key : folded.current;
      if (!key || collapsed.has(key) === shut) return;
      if (shut) folded.current = key;
      toggle(key);
    },
    extend: (step) => {
      const next = moveCursor(rows, cursor, step);
      if (!cursor || !next || next === cursor) return;
      setSelected(stretch(selected, cursor, next));
      moveTo(next);
    },
    all: () => setSelected(new Set(list.issues.map((i) => i.id))),
    open: () => {
      const row = rows.find((r) => r.key === cursor);
      if (row?.kind === "issue") {
        const identifier = row.issue.identifier;
        if (opener) opener.open(identifier);
        else void navigate({ to: "/$slug/issue/$identifier", params: { slug, identifier } });
      }
    },
    peek: () => setPeeking((open) => !open && cursor !== null),
    select: () => cursor && check(cursor, false),
    clear: () => (peeking ? setPeeking(false) : setSelected(new Set())),
  });

  // The same functions from one drawing to the next, so that rows stay memoized.
  const onCheck = useStable(check);
  const onMenu = useStable((issue: string, name: RowMenu | null) =>
    setMenu(name ? { issue, menu: name } : null),
  );
  const onHover = useStable((issue: string) => {
    if (!menu) setCursor(issue);
  });
  const onChange = useStable(update);

  const toggle = (key: string) => {
    const next = new Set(collapsed);
    if (!next.delete(key)) next.add(key);
    setCollapsed(next);
  };

  if (list.isPending) return <ListSkeleton />;
  if (list.error && list.issues.length === 0) {
    return (
      <EmptyState title={t("list.failed")}>
        <p className="mb-3">{errorMessage(list.error)}</p>
        <Button variant="outline" onClick={() => void list.refetch()}>
          {t("common.retry")}
        </Button>
      </EmptyState>
    );
  }
  if (rows.length === 0) return <EmptyState title={empty} />;

  const menuIssues = (id: string) => {
    if (selected.has(id)) return ticked;
    const issue = list.issues.find((i) => i.id === id);
    return issue ? [issue] : null;
  };

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <IssueMenu issuesAt={menuIssues}>
        <div ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
          <div className="relative w-full" style={{ height: virtual.getTotalSize() }}>
            {visible.map((item) => {
              const row = rows[item.index];
              if (!row) return null;
              return (
                <div
                  key={item.key}
                  className="absolute top-0 left-0 w-full"
                  style={{ height: item.size, transform: `translateY(${item.start}px)` }}
                >
                  {row.kind === "group" ? (
                    <GroupHeader
                      group={row.group}
                      depth={row.depth}
                      collapsed={row.collapsed}
                      onToggle={() => toggle(row.key)}
                      onCreate={() =>
                        createIssue({
                          ...(teamId && { teamId }),
                          projectId: filters.project ?? undefined,
                          cycleId: filters.cycle ?? undefined,
                          ...draftFor(
                            row.depth ? parts : grouping,
                            row.group,
                            teamId ? (lookups.teams.get(teamId)?.states ?? []) : [],
                          ),
                        })
                      }
                    />
                  ) : (
                    <ListRow
                      issue={row.issue}
                      ticked={selected.has(row.key)}
                      props={display.props}
                      indent={row.indent}
                      selecting={selected.size > 0}
                      active={cursor === row.key}
                      menu={menu?.issue === row.key ? menu.menu : null}
                      onCheck={onCheck}
                      onMenu={onMenu}
                      onHover={onHover}
                      onChange={onChange}
                    />
                  )}
                </div>
              );
            })}
          </div>
        </div>
      </IssueMenu>
      <BulkBar issues={ticked} onClear={() => setSelected(new Set())} />
      {peeked && <PeekPanel identifier={peeked.identifier} onClose={() => setPeeking(false)} />}
    </div>
  );
}

/**
 * A row. Memoized: moving the cursor must redraw the two rows it leaves and reaches, not every
 * row in sight.
 */
const ListRow = memo(function ListRow({
  issue,
  ticked,
  props,
  indent,
  selecting,
  active,
  menu,
  onCheck,
  onMenu,
  onHover,
  onChange,
}: {
  issue: IssueSummary;
  ticked: boolean;
  props: Display["props"];
  indent: number;
  selecting: boolean;
  active: boolean;
  menu: RowMenu | null;
  onCheck: (issue: string, range: boolean) => void;
  onMenu: (issue: string, menu: RowMenu | null) => void;
  onHover: (issue: string) => void;
  onChange: (issue: string, patch: IssuePatch) => void;
}) {
  return (
    <div className="h-full select-none" data-issue-menu={issue.id}>
      <IssueRow
        issue={issue}
        props={props}
        indent={indent}
        checked={ticked}
        selecting={selecting}
        onCheck={(range) => onCheck(issue.id, range)}
        active={active}
        menu={menu}
        onMenu={(name) => onMenu(issue.id, name)}
        onHover={() => onHover(issue.id)}
        onChange={(patch) => onChange(issue.id, patch)}
      />
    </div>
  );
});

function ListSkeleton() {
  return (
    <div role="status" aria-label={t("list.loading")} className="flex flex-col">
      <div className="h-[36.6px] bg-group" />
      {[220, 320, 180, 260, 300, 200].map((width) => (
        <div key={width} className="flex h-(--size-row-h) items-center gap-3 pl-(--size-row-pad-l)">
          <Skeleton className="size-3.5" />
          <Skeleton className="h-3 w-14" />
          <Skeleton className="h-3" style={{ width }} />
        </div>
      ))}
    </div>
  );
}
