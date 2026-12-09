/** The row of property chips under the description of the new-issue form. */

import { Bot, Tag } from "lucide-react";
import type { ReactNode } from "react";
import { Controller, type UseFormReturn } from "react-hook-form";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { PRIORITIES } from "@/lib/priority";
import {
  AssigneePicker,
  DelegatePicker,
  LabelPicker,
  PriorityPicker,
  ProjectPicker,
  StatusPicker,
} from "../pickers/property-pickers";
import { Chip } from "./chip";
import { type NewIssueForm, useValues } from "./form";
import { ScheduleChips } from "./schedule-chips";

export function NewIssueProperties({
  form,
  children,
}: {
  form: UseFormReturn<NewIssueForm>;
  /** More chips, after these. */
  children?: ReactNode;
}) {
  const { directory, lookups } = useWorkspace();
  const values = useValues(form);
  const state = lookups.states.get(values.stateId);
  const assignee = values.assigneeId ? lookups.users.get(values.assigneeId) : undefined;
  const delegate = values.delegateId ? lookups.users.get(values.delegateId) : undefined;
  const hasAgents = directory.users.some((u) => u.is_agent);
  const project = values.projectId ? lookups.projects.get(values.projectId) : undefined;
  return (
    <div className="flex flex-wrap gap-2 px-4 py-3">
      <Controller
        control={form.control}
        name="stateId"
        render={({ field }) => (
          <StatusPicker
            teamId={values.teamId}
            value={field.value}
            onChange={field.onChange}
            trigger={
              <Chip
                aria-label={`Status: ${state?.name}`}
                icon={<StatusIcon kind={state?.kind ?? 1} />}
              >
                {state?.name}
              </Chip>
            }
          />
        )}
      />
      <Controller
        control={form.control}
        name="priority"
        render={({ field }) => (
          <PriorityPicker
            value={field.value}
            onChange={field.onChange}
            trigger={
              <Chip
                aria-label={`Priority: ${PRIORITIES[field.value]}`}
                icon={<PriorityIcon priority={field.value} />}
              >
                {field.value ? PRIORITIES[field.value] : "Priority"}
              </Chip>
            }
          />
        )}
      />
      <Controller
        control={form.control}
        name="assigneeId"
        render={({ field }) => (
          <AssigneePicker
            value={field.value}
            onChange={field.onChange}
            trigger={
              <Chip
                aria-label={`Assignee: ${assignee?.name ?? "none"}`}
                icon={assignee ? <Avatar name={assignee.name} size={16} /> : <NoAvatar size={14} />}
              >
                {assignee?.name ?? "Assignee"}
              </Chip>
            }
          />
        )}
      />
      {hasAgents && (
        <Controller
          control={form.control}
          name="delegateId"
          render={({ field }) => (
            <DelegatePicker
              value={field.value}
              onChange={field.onChange}
              trigger={
                <Chip
                  aria-label={`Delegate: ${delegate?.name ?? "none"}`}
                  icon={
                    delegate ? <Avatar name={delegate.name} agent size={16} /> : <Bot size={14} />
                  }
                >
                  {delegate?.name}
                </Chip>
              }
            />
          )}
        />
      )}
      <Controller
        control={form.control}
        name="projectId"
        render={({ field }) => (
          <ProjectPicker
            value={field.value}
            onChange={field.onChange}
            trigger={
              <Chip
                aria-label={`Project: ${project?.name ?? "none"}`}
                icon={<ProjectIcon project={project} size={14} />}
              >
                {project?.name ?? "Project"}
              </Chip>
            }
          />
        )}
      />
      <ScheduleChips form={form} />
      <Controller
        control={form.control}
        name="labelIds"
        render={({ field }) => (
          <LabelPicker
            teamId={values.teamId}
            value={field.value}
            onChange={field.onChange}
            trigger={
              <Chip aria-label="Labels" icon={<Tag size={14} />}>
                {field.value.map((id) => lookups.labels.get(id)?.name).join(", ") || null}
              </Chip>
            }
          />
        )}
      />
      {children}
    </div>
  );
}
