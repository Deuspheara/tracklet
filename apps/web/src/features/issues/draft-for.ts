/** What a new issue starts with when it is filed under a heading. Pure. */
import type { IssueGroup, WorkflowStatus } from "@/api/generated";
import type { IssueDraft } from "@/features/shell/shell-state";
import type { Grouping } from "./display/model";

export function draftFor(by: Grouping, group: IssueGroup, states: WorkflowStatus[]): IssueDraft {
  const value = group.value ?? undefined;
  switch (by) {
    case "Status": {
      const state = states.find((s) => s.name === group.name && s.kind === group.kind);
      return { stateId: state?.id };
    }
    case "Priority":
      return { priority: value === undefined ? undefined : Number(value) };
    case "Assignee":
      return { assigneeId: value };
    case "Project":
      return value ? { projectId: value } : {};
    case "Cycle":
      return value ? { cycleId: value } : {};
    case "Label":
      return { labelIds: value ? [value] : [] };
    case "Team":
      return value ? { teamId: value } : {};
    case "Parent":
      return { parentId: value };
    default:
      return {};
  }
}
