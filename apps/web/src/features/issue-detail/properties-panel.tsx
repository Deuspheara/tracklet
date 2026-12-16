/** The rail beside an issue: every property, each opening its picker. */

import { Bot, Copy, CornerLeftUp, GitBranch, Link2, Plus, RefreshCw } from "lucide-react";
import type { IssueLink, IssuePatch, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { IconButton } from "@/components/tracklet/icon-button";
import { Dot, Pill } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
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
import { t } from "@/i18n";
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
  const team = lookups.teams.get(issue.team_id);
  const assignee = issue.assignee_id ? lookups.users.get(issue.assignee_id) : undefined;
  const delegate = issue.delegate_agent_id ? lookups.users.get(issue.delegate_agent_id) : undefined;
  const hasAgents = directory.users.some((u) => u.is_agent);
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;
  const cycle = issue.cycle_id ? lookups.cycles.get(issue.cycle_id) : undefined;
  const labels = issue.label_ids.flatMap((id) => lookups.labels.get(id) ?? []);
  return (
    <div className="flex flex-col px-4 pb-8">
      <div className="mb-[26px] flex h-11 items-center justify-end">
        <span className="flex gap-1.5 [&_button]:size-8 [&_button]:border [&_button]:border-subtle">
          <IconButton label={t("issue.copyLink")} onClick={() => copy(issue, "link")}>
            <Link2 size={15} />
          </IconButton>
          <IconButton label={t("issue.copyId")} onClick={() => copy(issue, "id")}>
            <Copy size={14} />
          </IconButton>
          <IconButton label={t("issue.copyBranch")} onClick={() => copy(issue, "branch")}>
            <GitBranch size={14} />
          </IconButton>
        </span>
      </div>
      <h2 className="flex h-8 items-center text-fg-tertiary">{t("projects.properties")}</h2>
      <div className="flex flex-col">
        <StatusPicker
          teamId={issue.team_id}
          value={issue.state_id}
          onChange={(state_id) => onChange({ state_id })}
          trigger={
            <Value
              aria-label={t("field.statusValue", { value: state?.name ?? "" })}
              icon={<StatusIcon kind={state?.kind ?? 1} />}
            >
              {state?.name}
            </Value>
          }
        />
        <Value
          icon={<TeamMark name={team?.name ?? ""} />}
          onClick={() => openPick("team", [issue])}
        >
          {team?.name}
        </Value>
        <PriorityPicker
          value={issue.priority}
          onChange={(priority) => onChange({ priority })}
          trigger={
            <Value
              aria-label={t("field.priorityValue", { value: PRIORITIES[issue.priority] ?? "" })}
              empty={issue.priority === 0}
              icon={<PriorityIcon priority={issue.priority} />}
            >
              {issue.priority === 0 ? t("field.setPriority") : PRIORITIES[issue.priority]}
            </Value>
          }
        />
        <AssigneePicker
          value={issue.assignee_id ?? null}
          onChange={(assignee_id) => onChange({ assignee_id })}
          trigger={
            <Value
              aria-label={t("issue.assigneeValue", { name: assignee?.name ?? t("common.none") })}
              empty={!assignee}
              icon={
                assignee ? (
                  <Avatar name={assignee.name} agent={assignee.is_agent} size={18} />
                ) : (
                  <NoAvatar size={16} />
                )
              }
            >
              {assignee?.name ?? t("issue.assign")}
            </Value>
          }
        />
        {(hasAgents || delegate) && (
          <DelegatePicker
            value={issue.delegate_agent_id ?? null}
            onChange={(delegate_agent_id) => onChange({ delegate_agent_id })}
            trigger={
              <Value
                aria-label={t("issue.delegateValue", { name: delegate?.name ?? t("common.none") })}
                empty={!delegate}
                icon={
                  delegate ? <Avatar name={delegate.name} agent size={18} /> : <Bot size={16} />
                }
              >
                {delegate?.name ?? t("issue.delegateAgent")}
              </Value>
            }
          />
        )}
        <EstimateProperty
          teamId={issue.team_id}
          value={issue.estimate ?? null}
          onChange={(estimate) => onChange({ estimate })}
        />
        <DueDateProperty value={issue.due_on ?? null} onChange={(due_on) => onChange({ due_on })} />
        <CyclePicker
          teamId={issue.team_id}
          value={issue.cycle_id ?? null}
          onChange={(cycle_id) => onChange({ cycle_id })}
          trigger={
            <Value
              aria-label={t("issue.cycleValue", { name: cycle ? cycle.name : t("common.none") })}
              empty={!cycle}
              icon={<RefreshCw size={15} />}
            >
              {cycle
                ? cycle.name || t("issue.cycleNumber", { number: cycle.number })
                : t("issue.setCycle")}
            </Value>
          }
        />
        <Value
          aria-label={t("issue.parentValue", { name: parent?.identifier ?? t("common.none") })}
          empty={!parent}
          icon={<CornerLeftUp size={15} />}
          onClick={() => openPick("parent", [issue])}
        >
          {parent ? `${parent.identifier} ${parent.title}` : t("issue.setParent")}
        </Value>
      </div>
      <Group title={t("issue.labels")}>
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
              <IconButton label={t("issue.addLabels")}>
                <Plus size={14} />
              </IconButton>
            }
          />
        </div>
      </Group>
      <Group title={t("projects.project")}>
        <div className="flex flex-col">
          <ProjectPicker
            value={issue.project_id ?? null}
            onChange={(project_id) => onChange({ project_id })}
            trigger={
              <Value
                aria-label={t("issue.projectValue", { name: project?.name ?? t("common.none") })}
                empty={!project}
                icon={<ProjectIcon project={project} size={15} />}
              >
                {project?.name ?? t("issue.setProject")}
              </Value>
            }
          />
          {project && (
            <MilestoneProperty issueId={issue.id} projectId={project.id} value={milestoneId} />
          )}
        </div>
      </Group>
    </div>
  );
}

/** A team's letter, as the Mac app marks it. */
function TeamMark({ name }: { name: string }) {
  return (
    <span aria-hidden className="flex size-4 items-center justify-center text-xs text-brand">
      {name.slice(0, 1)}
    </span>
  );
}
