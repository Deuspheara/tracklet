import { Link } from "@tanstack/react-router";
import { CalendarDays } from "lucide-react";
import { type DragEvent, memo } from "react";
import type { IssuePatch, IssueSummary } from "@/api/generated";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { Dot, Pill } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { EstimatePill } from "../estimate-pill";
import { IssueMenu } from "../issue-menu";
import { AssigneePicker, PriorityPicker, StatusPicker } from "../pickers/property-pickers";

/** What a dragged card carries. */
export const CARD_TYPE = "application/x-tracklet-issue";

/** Memoized: a board holds hundreds, and the pointer moving over one must not redraw the rest. */
export const BoardCard = memo(function BoardCard({
  issue,
  active,
  onChange,
}: {
  /** The card the keyboard is on. */
  active: boolean;
  issue: IssueSummary;
  /** The same function from one drawing to the next, or memoizing is for nothing. */
  onChange: (issue: string, patch: IssuePatch) => void;
}) {
  const { slug, lookups } = useWorkspace();
  const state = lookups.states.get(issue.state_id);
  const assignee = issue.assignee_id ? lookups.users.get(issue.assignee_id) : undefined;
  const project = issue.project_id ? lookups.projects.get(issue.project_id) : undefined;
  const labels = issue.label_ids.flatMap((id) => lookups.labels.get(id) ?? []);
  const drag = (e: DragEvent) => {
    e.dataTransfer.setData(CARD_TYPE, issue.id);
    e.dataTransfer.effectAllowed = "move";
  };
  return (
    <IssueMenu issues={[issue]}>
      <article
        draggable
        data-issue={issue.id}
        data-active={active || undefined}
        onDragStart={drag}
        aria-label={`${issue.identifier} ${issue.title}`}
        className="flex cursor-grab flex-col gap-1.5 rounded-lg border border-subtle bg-raised p-3 [content-visibility:auto] [contain-intrinsic-size:auto_96px] data-active:border-brand active:cursor-grabbing"
      >
        <div className="flex items-center justify-between">
          <span className="font-mono text-xs text-fg-meta">{issue.identifier}</span>
          <AssigneePicker
            value={issue.assignee_id ?? null}
            onChange={(assignee_id) => onChange(issue.id, { assignee_id })}
            trigger={
              <button
                type="button"
                aria-label={t("row.assignee", {
                  identifier: issue.identifier,
                  name: assignee?.name ?? t("common.none"),
                })}
                className="flex rounded-full"
              >
                {assignee ? (
                  <Avatar name={assignee.name} agent={assignee.is_agent} />
                ) : (
                  <NoAvatar />
                )}
              </button>
            }
          />
        </div>
        <div className="flex items-start gap-2">
          <StatusPicker
            teamId={issue.team_id}
            value={issue.state_id}
            onChange={(state_id) => onChange(issue.id, { state_id })}
            trigger={
              <button
                type="button"
                aria-label={t("row.status", {
                  identifier: issue.identifier,
                  name: state?.name ?? "",
                })}
                className="mt-[3px] flex shrink-0 rounded-sm"
              >
                <StatusIcon kind={state?.kind ?? 1} />
              </button>
            }
          />
          <Link
            to="/$slug/issue/$identifier"
            params={{ slug, identifier: issue.identifier }}
            draggable={false}
            className="line-clamp-2 font-medium text-fg"
          >
            {issue.title}
          </Link>
        </div>
        <div className="flex flex-wrap items-center gap-1">
          <PriorityPicker
            value={issue.priority}
            onChange={(priority) => onChange(issue.id, { priority })}
            trigger={
              <button
                type="button"
                aria-label={t("row.priority", { identifier: issue.identifier })}
                className="flex size-6 items-center justify-center rounded-md border border-subtle"
              >
                <PriorityIcon priority={issue.priority} />
              </button>
            }
          />
          {issue.estimate != null && <EstimatePill teamId={issue.team_id} value={issue.estimate} />}
          {issue.due_on != null && (
            <Pill lead={<CalendarDays size={14} />}>{formatDay(issue.due_on)}</Pill>
          )}
          {project && (
            <Pill lead={<ProjectIcon project={project} size={14} />}>{project.name}</Pill>
          )}
          {labels.map((l) => (
            <Pill key={l.id} lead={<Dot color={l.color} />}>
              {l.name}
            </Pill>
          ))}
        </div>
      </article>
    </IssueMenu>
  );
});
