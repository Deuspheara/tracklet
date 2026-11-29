/**
 * The headings a list is grouped under: which one an issue belongs to (as the server names them,
 * `web/issues/group.rs`) and what putting an issue there changes. Pure.
 */
import type { IssueGroup, IssuePatch, IssueSummary, WorkflowStatus } from "@/api/generated";
import type { Grouping } from "./display/model";

type States = Map<string, WorkflowStatus>;

/** The key of the heading `issue` belongs under; `null` when the list is not grouped so. */
export function groupKey(by: Grouping, issue: IssueSummary, states: States): string | null {
  const of = (prefix: string, id: string | null | undefined) => `${prefix}:${id ?? "none"}`;
  switch (by) {
    case "None":
      return null;
    case "Status": {
      const state = states.get(issue.state_id);
      return state ? `status:${state.kind}:${state.name}` : null;
    }
    case "Priority":
      return `priority:${issue.priority}`;
    case "Assignee":
      return of("assignee", issue.assignee_id);
    case "Project":
      return of("project", issue.project_id);
    case "Cycle":
      return of("cycle", issue.cycle_id);
    case "Label":
      return of("label", issue.label_ids[0]);
    case "Parent":
      return of("parent", issue.parent_id);
    case "Team":
      return of("team", issue.team_id);
    case "Milestone":
      return of("milestone", issue.milestone_id);
  }
}

/** Whether issues can be moved between these headings by changing them. */
export const canMove = (by: Grouping) => by !== "Team" && by !== "Milestone";

/**
 * The change that puts `issue` under `group`, or `null` where that cannot be done: its team has
 * no status of that name, or the grouping is not something to change.
 */
export function moveTo(
  by: Grouping,
  group: IssueGroup,
  issue: IssueSummary,
  teamStates: WorkflowStatus[],
): IssuePatch | null {
  const value = group.value ?? null;
  switch (by) {
    case "Status": {
      const state = teamStates.find((s) => s.name === group.name && s.kind === group.kind);
      return state ? { state_id: state.id } : null;
    }
    case "Priority":
      return value === null ? null : { priority: Number(value) };
    case "Assignee":
      return { assignee_id: value };
    case "Project":
      return { project_id: value };
    case "Cycle":
      return { cycle_id: value };
    case "Parent":
      return value === issue.id ? null : { parent_id: value };
    case "Label": {
      // The first label places the issue; the others stay.
      const others = issue.label_ids.slice(1).filter((id) => id !== value);
      return { label_ids: value ? [value, ...others] : [] };
    }
    default:
      return null;
  }
}
