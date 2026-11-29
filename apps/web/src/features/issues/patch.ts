/** Applying a change to cached issues before the server confirms it. Pure. */
import type { IssueDetail, IssuePage, IssuePatch, IssueSummary } from "@/api/generated";
import type { Fields } from "@/api/records";

/** `issue` as the patch will leave it. `null` clears; an absent field stays. */
export function patched(issue: IssueSummary, patch: IssuePatch): IssueSummary {
  const next: IssueSummary = { ...issue };
  if (patch.title != null) next.title = patch.title.trim();
  if (patch.state_id != null) next.state_id = patch.state_id;
  if (patch.priority != null) next.priority = patch.priority;
  if (patch.label_ids != null) next.label_ids = patch.label_ids;
  if (patch.assignee_id !== undefined) next.assignee_id = patch.assignee_id;
  if (patch.delegate_agent_id !== undefined) next.delegate_agent_id = patch.delegate_agent_id;
  if (patch.project_id !== undefined) next.project_id = patch.project_id;
  if (patch.cycle_id !== undefined) next.cycle_id = patch.cycle_id;
  if (patch.estimate !== undefined) next.estimate = patch.estimate;
  if (patch.due_on !== undefined) next.due_on = patch.due_on;
  if (patch.parent_id !== undefined) next.parent_id = patch.parent_id;
  return next;
}

/** The patch that puts back what `patch` is about to change. */
export function inverse(issue: IssueSummary, patch: IssuePatch): IssuePatch {
  const named = Object.keys(patch) as (keyof IssuePatch)[];
  return Object.fromEntries(
    named.filter((k) => patch[k] !== undefined).map((k) => [k, issue[k] ?? null]),
  );
}

/** A patch as the fields of the stored row. */
export function asFields({ due_on, ...patch }: IssuePatch): Fields<"issue"> {
  return {
    ...(patch as Fields<"issue">),
    ...(due_on !== undefined && { due_date: due_on }),
  };
}

const replace = (issues: IssueSummary[], id: string, patch: IssuePatch) =>
  issues.map((i) => (i.id === id ? patched(i, patch) : i));

/** What the cache holds of issues: a scrolled list, one page of it (a search) or an issue. */
export type CachedIssues = { pages: IssuePage[] } | IssuePage | IssueDetail;

/** The issue `id` among those a cached read holds. */
export function findCached(data: CachedIssues, id: string): IssueSummary | undefined {
  const issues =
    "pages" in data
      ? data.pages.flatMap((p) => p.items)
      : "items" in data
        ? data.items
        : [data.issue, ...data.children];
  return issues.find((i) => i.id === id);
}

export function patchCached<T extends CachedIssues>(data: T, id: string, patch: IssuePatch): T {
  const page = (p: IssuePage): IssuePage => ({ ...p, items: replace(p.items, id, patch) });
  if ("pages" in data) return { ...data, pages: data.pages.map(page) };
  if ("items" in data) return { ...data, ...page(data) };
  return {
    ...data,
    issue: data.issue.id === id ? patched(data.issue, patch) : data.issue,
    children: replace(data.children, id, patch),
  };
}
