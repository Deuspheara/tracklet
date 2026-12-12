/**
 * A saved draft of a new issue, in the JSON the desktop writes. What it names may be gone by the
 * time it is taken up, so ids are checked then. Pure.
 */

import { z } from "zod";
import type { Directory } from "@/api/generated";
import { defaultState, type NewIssueForm } from "@/features/issues/create/form";
import { isMember } from "@/lib/roles";

const optional = z.string().nullish().catch(null);

const draftData = z.object({
  title: z.string().catch(""),
  /** Markdown. */
  description: z.string().catch(""),
  sub_issues: z.string().catch(""),
  team: z.string().catch(""),
  state: optional,
  priority: z.number().catch(0),
  assignee: optional,
  /** The desktop keeps no delegate in a draft, and drops this one. */
  delegate: optional,
  parent: z.string().optional().catch(undefined),
  project: optional,
  labels: z.array(z.string()).catch([]),
  due: z.number().nullish().catch(null),
  estimate: z.number().nullish().catch(null),
  /** `[unit, every]`. */
  repeat: z.tuple([z.number(), z.number()]).nullish().catch(null),
});
export type DraftData = z.infer<typeof draftData>;

export function readDraft(json: string): DraftData {
  try {
    return draftData.parse(JSON.parse(json));
  } catch {
    return draftData.parse({});
  }
}

/** Whether there is anything worth keeping. */
export const hasText = (form: NewIssueForm, description: unknown[]) =>
  !!(form.title.trim() || form.subIssues.trim() || description.length);

export function toDraft(form: NewIssueForm, description: string, parent?: string): DraftData {
  return {
    title: form.title,
    description,
    sub_issues: form.subIssues,
    team: form.teamId,
    state: form.stateId,
    priority: form.priority,
    assignee: form.assigneeId,
    delegate: form.delegateId,
    parent,
    project: form.projectId,
    labels: form.labelIds,
    due: form.dueOn,
    estimate: form.estimate,
    repeat: form.repeat ? [form.repeat.unit, form.repeat.every] : null,
  };
}

export function fromDraft(directory: Directory, data: DraftData): NewIssueForm {
  const team = directory.teams.find((t) => t.id === data.team) ?? directory.teams[0];
  const teamId = team?.id ?? "";
  const kept = <T extends { id: string }>(rows: T[], id: string | null | undefined) =>
    id && rows.some((r) => r.id === id) ? id : null;
  return {
    teamId,
    title: data.title,
    stateId: kept(team?.states ?? [], data.state) ?? defaultState(directory, teamId),
    priority: Math.min(4, Math.max(0, Math.round(data.priority))),
    assigneeId: kept(directory.users.filter(isMember), data.assignee),
    delegateId: kept(
      directory.users.filter((u) => u.is_agent && isMember(u)),
      data.delegate,
    ),
    labelIds: data.labels.filter((id) => directory.labels.some((l) => l.id === id)),
    projectId: kept(directory.projects, data.project),
    estimate: data.estimate ?? null,
    dueOn: data.due ?? null,
    subIssues: data.sub_issues,
    repeat: data.repeat ? { unit: data.repeat[0], every: data.repeat[1] } : null,
  };
}
