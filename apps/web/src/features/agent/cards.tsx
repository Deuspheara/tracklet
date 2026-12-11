/** What the agent found or did, shown as the app shows it elsewhere. */

import { Link } from "@tanstack/react-router";
import { Box } from "lucide-react";
import { useState } from "react";
import { Avatar } from "@/components/tracklet/avatar";
import { Dot, Pill } from "@/components/tracklet/pill";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { ProgressBar } from "@/components/tracklet/progress";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { type Card, type Issue, stateKind, stateName } from "./results";

/** Issues shown before asking for the rest. */
const FIRST = 6;

const PROJECT_STATUS: Record<string, string> = {
  backlog: t("agent.project.backlog"),
  planned: t("agent.project.planned"),
  in_progress: t("agent.project.inProgress"),
  completed: t("agent.project.completed"),
  canceled: t("agent.project.canceled"),
};

const FRAME = "overflow-hidden rounded-2xl border border-subtle bg-raised";

function IssueRow({ issue }: { issue: Issue }) {
  const { slug } = useWorkspace();
  return (
    <li>
      <Link
        to="/$slug/issue/$identifier"
        params={{ slug, identifier: issue.identifier }}
        className="flex min-h-10 items-center gap-2.5 px-3.5 hover:bg-row-hover"
      >
        {issue.priority != null && <PriorityIcon priority={issue.priority} />}
        <span className="w-18 shrink-0 text-xs text-fg-tertiary tabular-nums">
          {issue.identifier}
        </span>
        <StatusIcon kind={stateKind(issue)} label={stateName(issue) ?? undefined} />
        <span className="min-w-0 flex-1 truncate text-fg">{issue.title}</span>
        {issue.project && (
          <span className="max-sm:hidden">
            <Pill lead={<Box size={12} aria-hidden />}>{issue.project}</Pill>
          </span>
        )}
        {issue.assignee && <Avatar name={issue.assignee} />}
      </Link>
    </li>
  );
}

function IssueList({ issues, total }: { issues: Issue[]; total: number }) {
  const [all, setAll] = useState(false);
  if (!issues.length) {
    return <p className={`${FRAME} px-3.5 py-2.5 text-fg-tertiary`}>{t("agent.noMatch")}</p>;
  }
  const shown = all ? issues : issues.slice(0, FIRST);
  const rest = issues.length - shown.length;
  return (
    <div className={FRAME}>
      <ul className="divide-y divide-subtle">
        {shown.map((issue) => (
          <IssueRow key={issue.identifier} issue={issue} />
        ))}
      </ul>
      {(rest > 0 || total > issues.length) && (
        <div className="flex items-center justify-between gap-3 border-t border-subtle px-3.5 py-2 text-xs text-fg-tertiary">
          <span>{t("agent.shownOf", { shown: shown.length, total })}</span>
          {rest > 0 && (
            <button
              type="button"
              className="font-medium hover:text-fg"
              onClick={() => setAll(true)}
            >
              {t("agent.showMore", { count: rest })}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

function IssueCard({ issue }: { issue: Issue }) {
  const { slug } = useWorkspace();
  const facts = [stateName(issue), issue.assignee, issue.project].filter(Boolean);
  return (
    <Link
      to="/$slug/issue/$identifier"
      params={{ slug, identifier: issue.identifier }}
      className={`${FRAME} flex flex-col gap-1.5 px-3.5 py-3 hover:bg-card-hover`}
    >
      <span className="flex items-center gap-2 text-xs text-fg-tertiary">
        <StatusIcon kind={stateKind(issue)} />
        <span className="tabular-nums">{issue.identifier}</span>
        {facts.length > 0 && <span className="truncate">· {facts.join(" · ")}</span>}
      </span>
      <span className="font-medium text-fg">{issue.title}</span>
      {issue.description && (
        <span className="line-clamp-2 text-xs text-fg-tertiary">{issue.description}</span>
      )}
      {!!issue.labels?.length && (
        <span className="flex flex-wrap gap-1.5">
          {issue.labels.map((label) => (
            <Pill key={label} lead={<Dot color="var(--t-text-tertiary)" />}>
              {label}
            </Pill>
          ))}
        </span>
      )}
    </Link>
  );
}

export function ResultCard({ card }: { card: Card }) {
  if (card.kind === "issues") return <IssueList issues={card.issues} total={card.total} />;
  if (card.kind === "issue") return <IssueCard issue={card.issue} />;
  if (card.kind === "names") {
    return (
      <ul className="flex flex-wrap gap-1.5">
        {card.names.slice(0, 20).map((name, i) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: names may repeat and never move
          <li key={i} className="rounded-full bg-control px-2.5 py-1 text-xs text-fg-secondary">
            {name}
          </li>
        ))}
        {card.names.length > 20 && (
          <li className="px-1 py-1 text-xs text-fg-tertiary">
            {t("agent.andMore", { count: card.names.length - 20 })}
          </li>
        )}
      </ul>
    );
  }
  return (
    <ul className={`${FRAME} divide-y divide-subtle`}>
      {card.projects.map((project) => (
        <li key={project.name} className="flex min-h-10 items-center gap-2.5 px-3.5">
          <Box size={14} aria-hidden className="text-fg-tertiary" />
          <span className="min-w-0 flex-1 truncate text-fg">{project.name}</span>
          <span className="text-xs text-fg-tertiary">
            {project.status && (PROJECT_STATUS[project.status] ?? project.status.replace("_", " "))}
          </span>
          {!!project.issues && (
            <ProgressBar percent={Math.round((100 * (project.done ?? 0)) / project.issues)} />
          )}
        </li>
      ))}
    </ul>
  );
}
