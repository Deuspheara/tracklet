/** The parts of an issue, put in order by dragging them or with the arrows of a row. */

import { ChevronDown, ChevronUp, Plus } from "lucide-react";
import type { DragEvent } from "react";
import type { IssueDetail } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { useShell } from "@/features/shell/shell-state";
import { t } from "@/i18n";
import { IssueReference } from "./issue-reference";
import { Section } from "./section";
import { placeBefore } from "./sub-order";

const SUB_TYPE = "application/x-tracklet-sub-issue";

export function SubIssuesSection({
  detail,
  onPlace,
}: {
  detail: IssueDetail;
  onPlace: (child: string, before: string | null) => void;
}) {
  const { createIssue } = useShell();
  const { issue, children } = detail;
  const done = issue.sub_issues;
  const order = children.map((c) => c.id);
  const drop = (event: DragEvent<HTMLDivElement>, over: string) => {
    const moved = event.dataTransfer.getData(SUB_TYPE);
    if (!moved) return;
    event.preventDefault();
    const box = event.currentTarget.getBoundingClientRect();
    const before = placeBefore(order, moved, over, event.clientY > box.top + box.height / 2);
    if (before !== undefined) onPlace(moved, before);
  };

  return (
    <Section
      title={
        done.total
          ? t("issue.subIssuesCount", { done: done.done, total: done.total })
          : t("issue.subIssues")
      }
      action={
        <IconButton
          label={t("issue.addSub")}
          onClick={() => createIssue({ teamId: issue.team_id, parentId: issue.id })}
        >
          <Plus size={14} />
        </IconButton>
      }
    >
      {children.map((child, i) => (
        // biome-ignore lint/a11y/noStaticElementInteractions: the arrows do the same by keyboard
        <div
          key={child.id}
          draggable={children.length > 1}
          onDragStart={(e) => e.dataTransfer.setData(SUB_TYPE, child.id)}
          onDragOver={(e) => e.dataTransfer.types.includes(SUB_TYPE) && e.preventDefault()}
          onDrop={(e) => drop(e, child.id)}
        >
          <IssueReference
            issue={child}
            controls={
              children.length > 1 && (
                <>
                  <IconButton
                    label={t("issue.moveUp", { identifier: child.identifier })}
                    disabled={i === 0}
                    onClick={() => onPlace(child.id, order[i - 1] ?? null)}
                  >
                    <ChevronUp size={14} />
                  </IconButton>
                  <IconButton
                    label={t("issue.moveDown", { identifier: child.identifier })}
                    disabled={i === children.length - 1}
                    onClick={() => onPlace(child.id, order[i + 2] ?? null)}
                  >
                    <ChevronDown size={14} />
                  </IconButton>
                </>
              )
            }
          />
        </div>
      ))}
    </Section>
  );
}
