/**
 * The issue's properties as a row of chips under its title, for a pane too narrow for the rail
 * (tablets). Each chip opens the same picker as the rail.
 */

import { CalendarDays, Plus, RefreshCw } from "lucide-react";
import type { ComponentProps, ReactNode } from "react";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { Dot } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import {
  AssigneePicker,
  CyclePicker,
  LabelPicker,
  PriorityPicker,
  ProjectPicker,
  StatusPicker,
} from "@/features/issues/pickers/property-pickers";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { PRIORITIES } from "@/lib/priority";

export function PropertyChips({
  issue,
  onChange,
}: {
  issue: IssueSummary;
  onChange: (patch: IssuePatch) => void;
}) {
  const { lookups } = useWorkspace();
  const state = lookups.states.get(issue.state_id);
  const assignee = issue.assignee_id ? lookups.users.get(issue.assignee_id) : undefined;
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;
  const cycle = issue.cycle_id ? lookups.cycles.get(issue.cycle_id) : undefined;
  const labels = issue.label_ids.flatMap((id) => lookups.labels.get(id) ?? []);
  const teamHasCycles = [...lookups.cycles.values()].some((c) => c.team_id === issue.team_id);
  return (
    <fieldset
      aria-label={t("projects.properties")}
      className="m-0 mt-3 flex min-w-0 flex-wrap gap-1.5 border-0 p-0"
    >
      <StatusPicker
        teamId={issue.team_id}
        value={issue.state_id}
        onChange={(state_id) => onChange({ state_id })}
        trigger={
          <Chip
            aria-label={t("field.statusValue", { value: state?.name ?? "" })}
            lead={<StatusIcon kind={state?.kind ?? 1} />}
          >
            {state?.name}
          </Chip>
        }
      />
      <PriorityPicker
        value={issue.priority}
        onChange={(priority) => onChange({ priority })}
        trigger={
          <Chip
            aria-label={t("field.priorityValue", { value: PRIORITIES[issue.priority] ?? "" })}
            lead={<PriorityIcon priority={issue.priority} />}
            empty={issue.priority === 0}
          >
            {issue.priority === 0 ? t("field.priority") : PRIORITIES[issue.priority]}
          </Chip>
        }
      />
      <AssigneePicker
        value={issue.assignee_id ?? null}
        onChange={(assignee_id) => onChange({ assignee_id })}
        trigger={
          <Chip
            aria-label={t("issue.assigneeValue", { name: assignee?.name ?? t("common.none") })}
            empty={!assignee}
            lead={
              assignee ? (
                <Avatar name={assignee.name} agent={assignee.is_agent} size={16} />
              ) : (
                <NoAvatar size={14} />
              )
            }
          >
            {assignee?.name ?? t("issue.assign")}
          </Chip>
        }
      />
      <LabelPicker
        teamId={issue.team_id}
        value={issue.label_ids}
        onChange={(label_ids) => onChange({ label_ids })}
        trigger={
          <Chip
            aria-label={t("issue.labelsValue", {
              names: labels.map((l) => l.name).join(", ") || t("common.none"),
            })}
            empty={labels.length === 0}
            lead={
              labels.length ? (
                labels.slice(0, 3).map((l) => <Dot key={l.id} color={l.color} />)
              ) : (
                <Plus size={13} />
              )
            }
          >
            {labels.length === 0
              ? t("issue.labels")
              : labels.length === 1
                ? labels[0]?.name
                : t("issue.labelCount", { count: labels.length })}
          </Chip>
        }
      />
      <ProjectPicker
        value={issue.project_id ?? null}
        onChange={(project_id) => onChange({ project_id })}
        trigger={
          <Chip
            aria-label={t("issue.projectValue", { name: project?.name ?? t("common.none") })}
            empty={!project}
            lead={<ProjectIcon project={project} size={13} />}
          >
            {project?.name ?? t("projects.project")}
          </Chip>
        }
      />
      {(cycle || teamHasCycles) && (
        <CyclePicker
          teamId={issue.team_id}
          value={issue.cycle_id ?? null}
          onChange={(cycle_id) => onChange({ cycle_id })}
          trigger={
            <Chip
              aria-label={t("issue.cycleValue", { name: cycle ? cycle.name : t("common.none") })}
              empty={!cycle}
              lead={<RefreshCw size={13} />}
            >
              {cycle
                ? cycle.name || t("issue.cycleNumber", { number: cycle.number })
                : t("issue.cycle")}
            </Chip>
          }
        />
      )}
      {issue.due_on != null && (
        <span className="inline-flex h-7 items-center gap-1.5 rounded-full border border-subtle px-2.5 text-xs text-fg-secondary">
          <CalendarDays size={13} />
          {formatDay(issue.due_on)}
        </span>
      )}
    </fieldset>
  );
}

function Chip({
  lead,
  empty = false,
  children,
  ...props
}: ComponentProps<"button"> & { lead: ReactNode; empty?: boolean }) {
  return (
    <button
      type="button"
      {...props}
      className={`ui-button inline-flex h-7 max-w-56 min-w-0 items-center gap-1.5 rounded-full border border-subtle px-2.5 text-xs hover:bg-popover-hover ${empty ? "text-fg-tertiary" : "text-fg-secondary"}`}
    >
      <span className="flex shrink-0 items-center gap-0.5">{lead}</span>
      <span className="truncate">{children}</span>
    </button>
  );
}
