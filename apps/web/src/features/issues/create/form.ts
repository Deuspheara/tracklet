/** What the new-issue form holds, and how it becomes a request. */

import { type UseFormReturn, useWatch } from "react-hook-form";
import { z } from "zod";
import type { Directory, Line, NewIssue } from "@/api/generated";
import { fromDraft } from "@/features/drafts/model";
import type { IssueDraft } from "@/features/shell/shell-state";
import { t } from "@/i18n";

export const newIssueSchema = z.object({
  teamId: z.guid(t("new.chooseTeam")),
  title: z.string().trim().min(1, t("new.needsTitle")).max(500, t("new.titleLong")),
  stateId: z.guid(),
  priority: z.number().int().min(0).max(4),
  assigneeId: z.guid().nullable(),
  /** The agent it is handed to. */
  delegateId: z.guid().nullable(),
  labelIds: z.array(z.guid()),
  projectId: z.guid().nullable(),
  estimate: z.number().int().nullable(),
  /** Days since 1970-01-01. */
  dueOn: z.number().int().nullable(),
  /** One title per line. */
  subIssues: z.string(),
  repeat: z.object({ unit: z.number().int(), every: z.number().int().min(1).max(365) }).nullable(),
});

export type NewIssueForm = z.infer<typeof newIssueSchema>;

/** The status a new issue starts in: the team's first "todo", else its first. */
export function defaultState(directory: Directory, teamId: string): string {
  const states = directory.teams.find((t) => t.id === teamId)?.states ?? [];
  return (states.find((s) => s.kind === 1) ?? states[0])?.id ?? "";
}

export function initialForm(directory: Directory, draft: IssueDraft): NewIssueForm {
  if (draft.saved) return fromDraft(directory, draft.saved.data);
  const mine = directory.teams.find((t) => t.member_ids.includes(directory.me.user_id));
  const teamId = draft.teamId ?? mine?.id ?? directory.teams[0]?.id ?? "";
  return {
    teamId,
    title: "",
    stateId: draft.stateId ?? defaultState(directory, teamId),
    priority: draft.priority ?? 0,
    assigneeId: draft.assigneeId ?? null,
    delegateId: null,
    labelIds: draft.labelIds ?? [],
    projectId: draft.projectId ?? null,
    estimate: null,
    dueOn: null,
    subIssues: "",
    repeat: null,
  };
}

export const toRequest = (
  form: NewIssueForm,
  description: Line[],
  draft: IssueDraft,
): NewIssue => ({
  team_id: form.teamId,
  title: form.title.trim(),
  description,
  state_id: form.stateId,
  priority: form.priority,
  assignee_id: form.assigneeId,
  delegate_agent_id: form.delegateId,
  label_ids: form.labelIds,
  project_id: form.projectId,
  parent_id: draft.parentId ?? draft.saved?.data.parent,
  // A cycle belongs to its team: choosing another team leaves it behind.
  cycle_id: form.teamId === draft.teamId ? draft.cycleId : undefined,
  estimate: form.estimate,
  due_on: form.dueOn,
  sub_issues: form.subIssues.split("\n").filter((title) => title.trim()),
  repeat: form.repeat,
});

/** The form as it stands, read in a way the compiler follows (`form.watch` it does not). */
export const useValues = (form: UseFormReturn<NewIssueForm>) =>
  useWatch({ control: form.control }) as NewIssueForm;
