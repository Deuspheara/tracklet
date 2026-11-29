/**
 * A board's columns and rows: one column per heading of the grouping, and one row ("swimlane")
 * per heading of the sub-grouping. Pure.
 */
import type { IssueGroup, IssueSummary, WorkflowStatus } from "@/api/generated";
import type { Grouping } from "../display/model";
import { groupKey } from "../groups";

export interface Column {
  group: IssueGroup;
  issues: IssueSummary[];
}

export interface Lane {
  /** Absent on a board without rows. */
  group?: IssueGroup;
  columns: Column[];
}

/** A team's statuses are its columns, whether or not they hold anything. */
export const statusColumns = (states: WorkflowStatus[]): IssueGroup[] =>
  states.map((s) => ({
    key: `status:${s.kind}:${s.name}`,
    name: s.name,
    kind: s.kind,
    color: s.color,
    state_ids: [s.id],
    count: 0,
    parts: [],
  }));

export function boardLanes({
  headings,
  issues,
  grouping,
  parts,
  states,
}: {
  /** The columns, in order. */
  headings: IssueGroup[];
  issues: IssueSummary[];
  grouping: Grouping;
  parts: Grouping;
  states: Map<string, WorkflowStatus>;
}): Lane[] {
  // Issues are placed by what they say now, so a card just dropped shows where it landed.
  const columns = (members: IssueSummary[]) => {
    const placed = Map.groupBy(members, (i) => groupKey(grouping, i, states));
    return headings.map((group) => ({ group, issues: placed.get(group.key) ?? [] }));
  };
  if (parts === "None") return [{ columns: columns(issues) }];
  const rows = new Map(headings.flatMap((g) => g.parts).map((p) => [p.key, p]));
  const members = Map.groupBy(issues, (i) => groupKey(parts, i, states));
  return [...rows.values()].map((group) => ({
    group,
    columns: columns(members.get(group.key) ?? []),
  }));
}
