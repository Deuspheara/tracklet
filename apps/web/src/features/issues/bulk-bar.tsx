/** What can be done with the ticked issues, floating over the bottom of the list. */

import { Archive, SignalHigh, Tag, User, Workflow, X } from "lucide-react";
import type { IssueSummary } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { useIssueCommands } from "@/features/issue-commands/commands";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { labelOptions, toggled } from "./pickers/options";
import {
  AssigneePicker,
  LabelPicker,
  PriorityPicker,
  StatusPicker,
} from "./pickers/property-pickers";
import { useIssueChanges } from "./use-bulk";

const ACTION =
  "flex h-7 items-center gap-1.5 rounded-full px-2.5 font-medium text-fg-secondary hover:bg-popover-hover";

export function BulkBar({ issues, onClear }: { issues: IssueSummary[]; onClear: () => void }) {
  const { directory } = useWorkspace();
  const { change, changeEach } = useIssueChanges();
  const commands = useIssueCommands()({ issues, place: "list" });
  const [first] = issues;
  if (!first) return null;
  const oneTeam = issues.every((i) => i.team_id === first.team_id);
  // The labels all of them carry; choosing one of those takes it off.
  const shared = labelOptions(directory, first.team_id)
    .map((o) => o.id)
    .filter((id) => issues.every((i) => i.label_ids.includes(id)));
  const label = (id: string) => {
    const on = !shared.includes(id);
    changeEach(
      issues.map((issue) => ({
        issue,
        patch: {
          label_ids:
            issue.label_ids.includes(id) === on ? issue.label_ids : toggled(issue.label_ids, id),
        },
      })),
    );
  };
  return (
    <div
      role="toolbar"
      aria-label={t("bulk.region")}
      className="absolute bottom-4 left-1/2 z-20 flex max-w-[calc(100%-16px)] -translate-x-1/2 items-center gap-1 overflow-x-auto rounded-xl border border-strong bg-popover p-1.5 shadow-xl"
    >
      <IconButton label={t("bulk.clear")} onClick={onClear}>
        <X size={14} />
      </IconButton>
      <span className="border-r border-subtle pr-2.5 font-medium whitespace-nowrap text-fg">
        {t("bulk.selected", { count: issues.length })}
      </span>
      {oneTeam && (
        <StatusPicker
          teamId={first.team_id}
          value={null}
          onChange={(state_id) => change(issues, { state_id })}
          trigger={
            <button type="button" className={ACTION}>
              <Workflow size={14} aria-hidden /> {t("field.status")}
            </button>
          }
        />
      )}
      <AssigneePicker
        value={null}
        onChange={(assignee_id) => change(issues, { assignee_id })}
        trigger={
          <button type="button" className={ACTION}>
            <User size={14} aria-hidden /> {t("issue.assignee")}
          </button>
        }
      />
      <PriorityPicker
        value={-1}
        onChange={(priority) => change(issues, { priority })}
        trigger={
          <button type="button" className={ACTION}>
            <SignalHigh size={14} aria-hidden /> {t("field.priority")}
          </button>
        }
      />
      {oneTeam && (
        <LabelPicker
          teamId={first.team_id}
          value={shared}
          onChange={(next) => {
            const id =
              next.find((l) => !shared.includes(l)) ?? shared.find((l) => !next.includes(l));
            if (id) label(id);
          }}
          trigger={
            <button type="button" className={ACTION}>
              <Tag size={14} aria-hidden /> {t("issue.labels")}
            </button>
          }
        />
      )}
      <button
        type="button"
        className={`${ACTION} border-l border-subtle`}
        onClick={() => {
          onClear();
          commands.find((c) => c.id === "archive")?.run();
        }}
      >
        <Archive size={14} aria-hidden /> {t("cmd.archive")}
      </button>
    </div>
  );
}
