/** The rail beside an issue: every property, each opening its picker. */
import { Bot, Box, Copy, CornerLeftUp, GitBranch, Link2, Plus, RefreshCw } from "lucide-react";
import type { IssueLink, IssuePatch, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { IconButton } from "@/components/tracklet/icon-button";
import { Dot, Pill } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { openPick } from "@/features/issue-commands/pick-store";
import { useCopyIssue } from "@/features/issues/copy";
import {
  AssigneePicker,
  CyclePicker,
  DelegatePicker,
  LabelPicker,
  PriorityPicker,
  ProjectPicker,
  StatusPicker,
} from "@/features/issues/pickers/property-pickers";
import { useWorkspace } from "@/features/workspace/context";
import { PRIORITIES } from "@/lib/priority";
import { MilestoneProperty } from "./milestone-property";
import { Group, Value } from "./property-row";
import { DueDateProperty, EstimateProperty } from "./typed-properties";

export function PropertiesPanel({
  issue,
  milestoneId,
  parent,
  onChange,
}: {
  parent?: IssueLink | null;
  issue: IssueSummary;
  milestoneId: string | null;
  onChange: (patch: IssuePatch) => void;
}) {
  const { directory, lookups } = useWorkspace();
  const copy = useCopyIssue();
  const state = lookups.states.get(issue.state_id);
  const assignee = issue.assignee_id ? lookups.users.get(issue.assignee_id) : undefined;
  const delegate = issue.delegate_agent_id ? lookups.users.get(issue.delegate_agent_id) : undefined;
  const hasAgents = directory.users.some((u) => u.is_agent);
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;
  const cycle = issue.cycle_id ? lookups.cycles.get(issue.cycle_id) : undefined;
  const labels = issue.label_ids.flatMap((id) => lookups.labels.get(id) ?? []);
  return (
    <div className="flex flex-col px-5 pt-2 pb-8">
      <div className="mb-2 flex items-center justify-between">
        <h2 className="text-xs font-medium text-fg-tertiary">Properties</h2>
        <span className="flex">
          <IconButton label="Copy link" onClick={() => copy(issue, "link")}>
            <Link2 size={15} />
          </IconButton>
          <IconButton label="Copy ID" onClick={() => copy(issue, "id")}>
            <Copy size={14} />
          </IconButton>
          <IconButton label="Copy git branch name" onClick={() => copy(issue, "branch")}>
            <GitBranch size={14} />
          </IconButton>
        </span>
      </div>
      <div className="flex flex-col gap-1">
        <StatusPicker
          teamId={issue.team_id}
          value={issue.state_id}
          onChange={(state_id) => onChange({ state_id })}
          trigger={
            <Value
              aria-label={`Status: ${state?.name}`}
              icon={<StatusIcon kind={state?.kind ?? 1} />}
            >
              {state?.name}
            </Value>
          }
        />
        <PriorityPicker
          value={issue.priority}
          onChange={(priority) => onChange({ priority })}
          trigger={
            <Value
              aria-label={`Priority: ${PRIORITIES[issue.priority]}`}
              empty={issue.priority === 0}
              icon={<PriorityIcon priority={issue.priority} />}
            >
              {issue.priority === 0 ? "Set priority" : PRIORITIES[issue.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={issue.assignee_id ?? null}
          onChange={(assignee_id) => onChange({ assignee_id })}
          trigger={
            <Value
              aria-label={`Assignee: ${assignee?.name ?? "none"}`}
              empty={!assignee}
              icon={
                assignee ? (
                  <Avatar name={assignee.name} agent={assignee.is_agent} size={18} />
                ) : (
                  <NoAvatar size={16} />
                )
              }
            >
              {assignee?.name ?? "Assign"}
            </Value>
          }
        />
        {(hasAgents || delegate) && (
          <DelegatePicker
            value={issue.delegate_agent_id ?? null}
            onChange={(delegate_agent_id) => onChange({ delegate_agent_id })}
            trigger={
              <Value
                aria-label={`Delegate: ${delegate?.name ?? "none"}`}
                empty={!delegate}
                icon={
                  delegate ? <Avatar name={delegate.name} agent size={18} /> : <Bot size={16} />
                }
              >
                {delegate?.name ?? "Delegate to agent"}
              </Value>
            }
          />
        )}
      </div>
      <Group title="Estimate">
        <EstimateProperty
          teamId={issue.team_id}
          value={issue.estimate ?? null}
          onChange={(estimate) => onChange({ estimate })}
        />
      </Group>
      <Group title="Labels">
        <div className="flex flex-wrap items-center gap-1.5">
          {labels.map((l) => (
            <Pill key={l.id} lead={<Dot color={l.color} />}>
              {l.name}
            </Pill>
          ))}
          <LabelPicker
            teamId={issue.team_id}
            value={issue.label_ids}
            onChange={(label_ids) => onChange({ label_ids })}
            trigger={
              <IconButton label="Add labels">
                <Plus size={14} />
              </IconButton>
            }
          />
        </div>
      </Group>
      <Group title="Project">
        <ProjectPicker
          value={issue.project_id ?? null}
          onChange={(project_id) => onChange({ project_id })}
          trigger={
            <Value
              aria-label={`Project: ${project?.name ?? "none"}`}
              empty={!project}
              icon={<Box size={15} style={{ color: project?.color }} />}
            >
              {project?.name ?? "Set project"}
            </Value>
          }
        />
      </Group>
      {project && (
        <Group title="Milestone">
          <MilestoneProperty issueId={issue.id} projectId={project.id} value={milestoneId} />
        </Group>
      )}
      <Group title="Cycle">
        <CyclePicker
          teamId={issue.team_id}
          value={issue.cycle_id ?? null}
          onChange={(cycle_id) => onChange({ cycle_id })}
          trigger={
            <Value
              aria-label={`Cycle: ${cycle ? cycle.name : "none"}`}
              empty={!cycle}
              icon={<RefreshCw size={15} />}
            >
              {cycle ? cycle.name || `Cycle ${cycle.number}` : "Set cycle"}
            </Value>
          }
        />
      </Group>
      <Group title="Parent">
        <Value
          aria-label={`Parent issue: ${parent?.identifier ?? "none"}`}
          empty={!parent}
          icon={<CornerLeftUp size={15} />}
          onClick={() => openPick("parent", [issue])}
        >
          {parent ? `${parent.identifier} ${parent.title}` : "Set parent"}
        </Value>
      </Group>
      <Group title="Due date">
        <DueDateProperty value={issue.due_on ?? null} onChange={(due_on) => onChange({ due_on })} />
      </Group>
    </div>
  );
}
