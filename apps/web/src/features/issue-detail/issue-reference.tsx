/** One issue named on another's page, with a button to undo the link where there is one. */
import { Link } from "@tanstack/react-router";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import type { IssueLink } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { useWorkspace } from "@/features/workspace/context";

export function IssueReference({
  issue,
  note,
  remove,
  controls,
  plain,
  trail,
}: {
  issue: IssueLink;
  note?: string;
  remove?: { label: string; run: () => void };
  /** More buttons, shown like the one that undoes the link. */
  controls?: ReactNode;
  /** A part of the page's own issue: indented, its number left to the tooltip. */
  plain?: boolean;
  trail?: ReactNode;
}) {
  const { slug, lookups } = useWorkspace();
  const state = lookups.states.get(issue.state_id);
  return (
    <div className="group flex items-center rounded-(--radius-item) hover:bg-row-hover">
      <Link
        to="/$slug/issue/$identifier"
        params={{ slug, identifier: issue.identifier }}
        title={plain ? issue.identifier : undefined}
        className={`flex h-(--size-sub-row-h) min-w-0 flex-1 items-center gap-2.5 ${plain ? "pr-3 pl-10" : "px-2"}`}
      >
        {note && <span className="w-24 shrink-0 text-xs text-fg-tertiary">{note}</span>}
        <StatusIcon kind={state?.kind ?? 1} label={state?.name} />
        <span className={plain ? "sr-only" : "shrink-0 font-mono text-xs text-fg-meta"}>
          {issue.identifier}
        </span>
        <span className="truncate font-medium text-fg">{issue.title}</span>
        {trail && <span className="ml-auto flex shrink-0 items-center gap-1.5">{trail}</span>}
      </Link>
      {(remove || controls) && (
        <div className="mr-1 flex opacity-0 group-focus-within:opacity-100 group-hover:opacity-100">
          {controls}
          {remove && (
            <IconButton label={remove.label} onClick={remove.run}>
              <X size={14} />
            </IconButton>
          )}
        </div>
      )}
    </div>
  );
}
