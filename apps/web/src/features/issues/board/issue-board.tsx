/** Issues as a board: a column per heading, cards dragged between them. */

import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Plus } from "lucide-react";
import { type Ref, useEffect, useImperativeHandle, useRef, useState } from "react";
import { errorMessage } from "@/api/errors";
import type { IssueGroup, IssuePatch, IssueSummary } from "@/api/generated";
import { rankIssueMutation } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { IconButton } from "@/components/tracklet/icon-button";
import { Skeleton } from "@/components/ui/skeleton";
import { rememberOrder } from "@/features/commands/siblings";
import { useIssueSubject } from "@/features/issue-commands/subject";
import { PeekPanel } from "@/features/peek/peek-panel";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { invalidate } from "@/features/workspace/live";
import { t } from "@/i18n";
import { useStable } from "@/lib/use-stable";
import { type Display, type Grouping, partsOf } from "../display/model";
import { draftFor } from "../draft-for";
import { canMove, moveTo } from "../groups";
import { groupName, HeadingIcon } from "../heading";
import { IssueMenu } from "../issue-menu";
import { useUpdateIssue } from "../mutations";
import { type IssueFilters, useIssueList } from "../queries";
import { type ListKeys, useListKeys } from "../use-list-keys";
import { BoardCard, CARD_TYPE } from "./board-card";
import { boardLanes, type Column, type Lane, statusColumns } from "./columns";
import { dropIndex, stepCursor } from "./cursor";

/** Most issues a board loads; the list shows them all. */
const MOST = 1000;

export function IssueBoard({
  teamId,
  filters,
  display,
}: {
  teamId?: string;
  filters: IssueFilters;
  display: Display;
}) {
  const { id: ws, slug, lookups } = useWorkspace();
  // A board needs columns: an ungrouped one shows statuses.
  const grouping: Grouping = display.grouping === "None" ? "Status" : display.grouping;
  const parts = display.grouping === "None" ? "None" : partsOf(display);
  const list = useIssueList({
    ...filters,
    display: JSON.stringify({ ...JSON.parse(filters.display ?? "{}"), grouping }),
    limit: 200,
  });
  // A card moves at once, and back if the server refuses.
  const update = useUpdateIssue();
  // One function for as long as the board stands, so that its cards stay memoized.
  const change = useStable(update);
  const { loadMore, hasMore, issues } = list;
  // Keys and the command menu act on the card under the cursor: moved by the keys, the pointer
  // or the focus.
  const [cursor, setCursor] = useState<string | null>(null);
  const [peeking, setPeeking] = useState(false);
  const current = issues.find((i) => i.id === cursor);
  useIssueSubject({ issues: current ? [current] : [], place: "list" });
  const point = (event: { target: EventTarget }) => {
    const card = (event.target as Element).closest("[data-issue]");
    if (card) setCursor(card.getAttribute("data-issue"));
  };
  // Only the cards in sight are drawn, so a column is asked to bring one into view.
  const columns = useRef(new Map<number, ColumnHandle>());
  const navigate = useNavigate();
  const client = useQueryClient();
  const rank = useMutation({
    ...rankIssueMutation(),
    onSettled: () => invalidate(client, ws, new Set(["listIssues", "getIssue"])),
  });
  useEffect(() => {
    if (hasMore && issues.length < MOST) loadMore();
  });

  if (list.isPending) {
    return (
      <div role="status" aria-label={t("board.loading")} className="flex gap-3 p-3">
        {[1, 2, 3, 4].map((n) => (
          <Skeleton key={n} className="h-64 w-(--size-board-col)" />
        ))}
      </div>
    );
  }
  if (list.error && issues.length === 0) {
    return <EmptyState title={t("board.failed")}>{errorMessage(list.error)}</EmptyState>;
  }
  const team = teamId ? lookups.teams.get(teamId) : undefined;
  const headings =
    grouping === "Status" && team
      ? statusColumns(team.states).map((column) => ({
          ...column,
          parts: list.groups.find((g) => g.key === column.key)?.parts ?? [],
        }))
      : list.groups;
  const lanes = boardLanes({ headings, issues, grouping, parts, states: lookups.states });
  // An issue opened from here is stepped through column by column.
  rememberOrder(lanes.flatMap((l) => l.columns.flatMap((c) => c.issues.map((i) => i.identifier))));

  /** Every column of every row, in the order the cursor walks them. */
  const slots = lanes.flatMap((lane) => lane.columns.map((column) => ({ lane, column })));
  const placeOf = (id: string | null) => {
    for (const [column, slot] of slots.entries()) {
      const row = slot.column.issues.findIndex((i) => i.id === id);
      if (row >= 0) return { column, row };
    }
    return null;
  };

  /**
   * Put a card in a column (and on a board with rows, in a row), after `index` of the cards
   * already there.
   */
  const place = (id: string, column: Column, row: IssueGroup | undefined, index: number) => {
    const issue = issues.find((i) => i.id === id);
    if (!issue) return;
    const states = lookups.teams.get(issue.team_id)?.states ?? [];
    const patch: IssuePatch = {
      ...moveTo(grouping, column.group, issue, states),
      ...(row && moveTo(parts, row, issue, states)),
    };
    const moves = Object.keys(patch).length > 0 && changes(issue, patch);
    if (moves) update(issue.id, patch);
    const others = column.issues.filter((i) => i.id !== id).map((i) => i.id);
    const stays = !moves && column.issues.findIndex((i) => i.id === id) === index;
    if (!stays && others.length > 0) {
      rank.mutate({ path: { ws, issue: id }, body: { others, index } });
    }
  };

  const step = (across: number, down: number) => {
    const next = stepCursor(
      slots.map((slot) => slot.column.issues.length),
      placeOf(cursor),
      across,
      down,
    );
    const id = next && slots[next.column]?.column.issues[next.row]?.id;
    if (!id) return;
    setCursor(id);
    columns.current.get(next.column)?.show(next.row);
  };
  /** Move the cursor card: `down` places in its column, or `across` columns over. */
  const carry = (across: number, down: number) => {
    const at = placeOf(cursor);
    const target = at && slots[at.column + across];
    if (!at || !cursor || !target) return;
    // Some headings cannot be moved to.
    if (across !== 0 && !canMove(grouping)) return;
    const others = target.column.issues.filter((i) => i.id !== cursor).length;
    const index = Math.min(others, Math.max(0, at.row + down));
    place(cursor, target.column, target.lane.group, index);
  };

  return (
    <div className="relative flex min-h-0 flex-1 flex-col">
      <BoardKeys
        keys={{
          move: (by) => step(0, by),
          across: (by, carried) => (carried ? carry(by, 0) : step(by, 0)),
          extend: (by) => carry(0, by),
          open: () => {
            if (!current) return;
            const { identifier } = current;
            void navigate({ to: "/$slug/issue/$identifier", params: { slug, identifier } });
          },
          peek: () => setPeeking((open) => !open && cursor !== null),
          select: () => {},
          clear: () => setPeeking(false),
        }}
      />
      <IssueMenu
        issuesAt={(id) => {
          const issue = issues.find((i) => i.id === id);
          return issue ? [issue] : null;
        }}
      >
        {/* biome-ignore lint/a11y/noStaticElementInteractions: only notes where the pointer is */}
        <div
          className="flex min-h-0 flex-1 flex-col overflow-auto"
          onMouseOver={point}
          onFocus={point}
        >
          {lanes.map((lane, at) => (
            <BoardLane
              key={lane.group?.key ?? "all"}
              handles={columns.current}
              first={at * lane.columns.length}
              lane={lane}
              grouping={grouping}
              teamId={teamId}
              fill={lanes.length === 1 && !lane.group}
              cursor={cursor}
              onDrop={(id, column, index) => place(id, column, lane.group, index)}
              onChange={change}
            />
          ))}
        </div>
      </IssueMenu>
      {peeking && current && (
        <PeekPanel identifier={current.identifier} onClose={() => setPeeking(false)} />
      )}
      {list.total > issues.length && !hasMore && (
        <p className="border-t border-subtle px-4 py-2 text-xs text-fg-tertiary">
          {t("board.showing", { shown: issues.length, total: list.total })}
        </p>
      )}
    </div>
  );
}

/** Whether a patch says something the issue does not already. */
const changes = (issue: IssueSummary, patch: IssuePatch) =>
  Object.entries(patch).some(
    ([field, value]) =>
      JSON.stringify(issue[field as keyof IssueSummary] ?? null) !== JSON.stringify(value),
  );

/** The keys, bound once the board has its cards. */
function BoardKeys({ keys }: { keys: ListKeys }) {
  useListKeys(keys);
  return null;
}

function BoardLane({
  lane,
  grouping,
  teamId,
  fill,
  cursor,
  onDrop,
  onChange,
  handles,
  first,
}: {
  /** Where each column says how to show one of its cards, by its place on the board. */
  handles: Map<number, ColumnHandle>;
  /** The place of this row's first column. */
  first: number;
  cursor: string | null;
  lane: Lane;
  grouping: Grouping;
  teamId?: string;
  /** The only row of the board takes its height; rows among others take their cards'. */
  fill: boolean;
  onDrop: (issue: string, column: Column, index: number) => void;
  onChange: (issue: string, patch: IssuePatch) => void;
}) {
  return (
    <section
      aria-label={lane.group && groupName(lane.group)}
      className={`flex flex-col ${fill ? "min-h-0 flex-1" : "shrink-0"}`}
    >
      {lane.group && (
        <header className="sticky left-0 flex h-9 w-fit items-center gap-2 px-4">
          <span className="flex" aria-hidden>
            <HeadingIcon group={lane.group} />
          </span>
          <h2 className="font-medium text-fg">{groupName(lane.group)}</h2>
        </header>
      )}
      <div className={`flex gap-2 p-1.5 ${fill ? "min-h-0 flex-1" : "max-h-[60vh]"}`}>
        {lane.columns.map((column, at) => (
          <BoardColumn
            key={column.group.key}
            ref={(handle) => {
              if (handle) handles.set(first + at, handle);
              else handles.delete(first + at);
            }}
            column={column}
            grouping={grouping}
            teamId={teamId}
            cursor={cursor}
            onDrop={(id, index) => onDrop(id, column, index)}
            onChange={onChange}
          />
        ))}
      </div>
    </section>
  );
}

interface ColumnHandle {
  /** Scroll the card at this place into view. */
  show(row: number): void;
}

/** A card of one line with its pills, and the space under it. */
const CARD_H = 96;
const CARD_GAP = 8;

function BoardColumn({
  column,
  grouping,
  teamId,
  cursor,
  onDrop,
  onChange,
  ref,
}: {
  ref: Ref<ColumnHandle>;
  cursor: string | null;
  column: Column;
  grouping: Grouping;
  teamId?: string;
  onDrop: (issue: string, index: number) => void;
  onChange: (issue: string, patch: IssuePatch) => void;
}) {
  // The virtualiser changes in place, which the compiler's memoising would miss.
  "use no memo";
  const { lookups } = useWorkspace();
  const { createIssue } = useShell();
  const [over, setOver] = useState(false);
  const { group, issues } = column;
  const states = teamId ? (lookups.teams.get(teamId)?.states ?? []) : [];
  const element = useRef<HTMLElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const virtual = useVirtualizer({
    count: issues.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => CARD_H,
    getItemKey: (i) => issues[i]?.id ?? i,
    gap: CARD_GAP,
    paddingEnd: CARD_GAP,
    overscan: 6,
    // Until the column is measured, as in a test, enough cards to fill a screen.
    initialRect: { width: 0, height: 800 },
  });
  useImperativeHandle(ref, () => ({
    show: (row) => {
      // The column itself first: it may be off to the side, or in a row further down.
      element.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
      virtual.scrollToIndex(row, { align: "auto" });
    },
  }));
  return (
    <section
      ref={element}
      aria-label={groupName(group)}
      onDragOver={(e) => {
        if (!canMove(grouping) || !e.dataTransfer.types.includes(CARD_TYPE)) return;
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget as Node)) setOver(false);
      }}
      onDrop={(e) => {
        e.preventDefault();
        setOver(false);
        const id = e.dataTransfer.getData(CARD_TYPE);
        const cards = [...e.currentTarget.querySelectorAll<HTMLElement>("[data-issue]")];
        const middles = cards
          .filter((card) => card.dataset.issue !== id)
          .map((card) => card.getBoundingClientRect())
          .map((box) => box.top + box.height / 2);
        // The cards scrolled past are not drawn, and count all the same.
        const from = Number(cards[0]?.closest<HTMLElement>("[data-index]")?.dataset.index ?? 0);
        const past = issues.slice(0, from).filter((i) => i.id !== id).length;
        onDrop(id, past + dropIndex(middles, e.clientY));
      }}
      className={`flex min-h-24 w-(--size-board-col) shrink-0 flex-col rounded-(--radius-card) ${over ? "bg-brand-soft" : "bg-group/60"}`}
    >
      <header className="flex h-10 shrink-0 items-center gap-2 pr-2 pl-3">
        <span className="flex" aria-hidden>
          <HeadingIcon group={group} />
        </span>
        <h2 className="truncate font-medium text-fg">{groupName(group)}</h2>
        <span className="text-fg-tertiary">{issues.length}</span>
        <IconButton
          label={t("group.newIn", { group: groupName(group) })}
          className="ml-auto"
          onClick={() => createIssue({ teamId, ...draftFor(grouping, group, states) })}
        >
          <Plus size={14} />
        </IconButton>
      </header>
      {/* Sorted cards come and go as a column scrolls: the browser must not move the view. */}
      <div ref={scroller} className="min-h-0 flex-1 overflow-y-auto px-2 [overflow-anchor:none]">
        <div className="relative" style={{ height: virtual.getTotalSize() }}>
          {virtual.getVirtualItems().map((item) => {
            const issue = issues[item.index];
            if (!issue) return null;
            return (
              <div
                key={item.key}
                ref={virtual.measureElement}
                data-index={item.index}
                className="absolute top-0 left-0 w-full"
                style={{ transform: `translateY(${item.start}px)` }}
              >
                <BoardCard issue={issue} active={issue.id === cursor} onChange={onChange} />
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}
