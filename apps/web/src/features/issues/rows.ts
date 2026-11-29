/**
 * Turns the loaded pages of a list into the rows on screen: headings, then their issues. Pure.
 * Issues are placed by what they say now, so one that was just changed shows under its new
 * heading before the server answers.
 */
import type { IssueGroup, IssueSummary, WorkflowStatus } from "@/api/generated";
import type { Grouping } from "./display/model";
import { groupKey } from "./groups";

export type ListRow =
  | { kind: "group"; key: string; group: IssueGroup; depth: 0 | 1; collapsed: boolean }
  | { kind: "issue"; key: string; issue: IssueSummary; indent: number };

export interface Layout {
  grouping: Grouping;
  parts: Grouping;
  nested: boolean;
  /** Show headings that have no issue. */
  empty: boolean;
}

export interface Input {
  groups: IssueGroup[];
  issues: IssueSummary[];
  layout: Layout;
  states: Map<string, WorkflowStatus>;
  collapsed: ReadonlySet<string>;
  /** A heading the server has not sent: an issue was just moved under it. */
  heading: (by: Grouping, key: string, issue: IssueSummary) => IssueGroup;
}

/** The server's workflow order: started, todo, backlog, done, canceled. */
const RANK = [2, 1, 0, 3, 4];
const rankOf = (group: IssueGroup) => (group.kind == null ? 0 : (RANK[group.kind] ?? 5));

interface Bucket {
  group: IssueGroup;
  parts: Map<string, Bucket>;
  issues: IssueSummary[];
}

const bucket = (group: IssueGroup): Bucket => ({ group, parts: new Map(), issues: [] });

/** The known headings in their order; a new status heading takes its place in the workflow. */
function seed(groups: IssueGroup[]): Map<string, Bucket> {
  return new Map(groups.map((g) => [g.key, bucket(g)]));
}

function ordered(buckets: Map<string, Bucket>): Bucket[] {
  // Stable: headings of one rank keep the order they came in.
  return [...buckets.values()].sort((a, b) => rankOf(a.group) - rankOf(b.group));
}

export function buildRows(input: Input): ListRow[] {
  const { layout, states, collapsed } = input;
  if (layout.grouping === "None") return issueRows(input.issues, layout.nested);

  const top = seed(input.groups);
  for (const group of input.groups) {
    const found = top.get(group.key);
    if (found) found.parts = seed(group.parts);
  }
  const place = (
    into: Map<string, Bucket>,
    by: Grouping,
    issue: IssueSummary,
  ): Bucket | undefined => {
    const key = groupKey(by, issue, states);
    if (key === null) return undefined;
    let found = into.get(key);
    if (!found) {
      found = bucket(input.heading(by, key, issue));
      into.set(key, found);
    }
    return found;
  };
  for (const issue of input.issues) {
    const group = place(top, layout.grouping, issue);
    if (!group) continue;
    const part = layout.parts === "None" ? undefined : place(group.parts, layout.parts, issue);
    (part ?? group).issues.push(issue);
  }

  const rows: ListRow[] = [];
  for (const { group, parts, issues } of ordered(top)) {
    const under = ordered(parts).filter((p) => p.issues.length > 0);
    const loaded = issues.length + under.reduce((n, p) => n + p.issues.length, 0);
    if (loaded === 0 && !(layout.empty && group.count === 0)) continue;
    const folded = collapsed.has(group.key);
    rows.push({ kind: "group", key: group.key, group, depth: 0, collapsed: folded });
    if (folded) continue;
    rows.push(...issueRows(issues, layout.nested));
    for (const part of under) {
      const key = `${group.key}/${part.group.key}`;
      const shut = collapsed.has(key);
      rows.push({ kind: "group", key, group: part.group, depth: 1, collapsed: shut });
      if (!shut) rows.push(...issueRows(part.issues, layout.nested));
    }
  }
  return rows;
}

/** In a nested list a sub-issue is indented once more than its parent listed above it. */
function issueRows(issues: IssueSummary[], nested: boolean): ListRow[] {
  const depth = new Map<string, number>();
  return issues.map((issue): ListRow => {
    const above = nested && issue.parent_id ? depth.get(issue.parent_id) : undefined;
    const indent = above === undefined ? 0 : above + 1;
    depth.set(issue.id, indent);
    return { kind: "issue", key: issue.id, issue, indent };
  });
}

/** The next issue row from `from` in the direction of `step`, or `from` when there is none. */
export function moveCursor(rows: ListRow[], from: string | null, step: 1 | -1): string | null {
  const issues = rows.flatMap((r) => (r.kind === "issue" ? [r.key] : []));
  if (issues.length === 0) return null;
  const at = from ? issues.indexOf(from) : -1;
  if (at === -1) return issues[0] ?? null;
  return issues[Math.min(issues.length - 1, Math.max(0, at + step))] ?? null;
}
