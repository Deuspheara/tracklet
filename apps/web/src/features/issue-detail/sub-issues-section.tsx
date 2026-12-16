/** The parts of an issue, put in order by dragging them or with the arrows of a row. */

import { ChevronDown, ChevronUp, Plus } from "lucide-react";
import type { DragEvent } from "react";
import type { IssueDetail } from "@/api/generated";
import { Avatar } from "@/components/tracklet/avatar";
import { IconButton } from "@/components/tracklet/icon-button";
import { Dot, Pill } from "@/components/tracklet/pill";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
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

  const add = () => createIssue({ teamId: issue.team_id, parentId: issue.id });

  // With no part yet there is one button, as on the Mac.
  if (children.length === 0)
    return (
      <section aria-label={t("issue.subIssues")} className="mt-3.5 border-b border-subtle pb-3.5">
        <button
          type="button"
          onClick={add}
          className="ui-button flex h-7 items-center gap-2 rounded-full px-2.5 text-fg-secondary hover:bg-row-hover"
        >
          <Plus size={14} aria-hidden />
          {t("new.addSubs")}
        </button>
      </section>
    );

  return (
    <Section
      flush
      title={t("issue.subIssues")}
      count={done.total ? done : undefined}
      action={
        <IconButton label={t("issue.addSub")} onClick={add}>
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
            plain
            trail={<Trail child={child} />}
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

/** The labels and the assignee at the end of a part's row. */
function Trail({ child }: { child: IssueDetail["children"][number] }) {
  const { lookups } = useWorkspace();
  const who = child.assignee_id ? lookups.users.get(child.assignee_id) : undefined;
  return (
    <>
      {child.label_ids.slice(0, 3).map((id) => {
        const label = lookups.labels.get(id);
        return (
          label && (
            <span key={id} className="flex max-sm:hidden">
              <Pill lead={<Dot color={label.color} />}>{label.name}</Pill>
            </span>
          )
        );
      })}
      {who && <Avatar name={who.name} agent={who.is_agent} size={20} />}
    </>
  );
}
