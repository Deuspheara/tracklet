import { ChevronDown, Plus } from "lucide-react";
import type { IssueGroup } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { t } from "@/i18n";
import { groupName, HeadingIcon } from "./heading";

const STATUSES = ["backlog", "todo", "progress", "done", "canceled"];

/** The heading of a group: folds it, and files an issue straight into it. */
export function GroupHeader({
  group,
  depth,
  collapsed,
  onToggle,
  onCreate,
}: {
  group: IssueGroup;
  /** 1 for a heading under a heading. */
  depth: 0 | 1;
  collapsed: boolean;
  onToggle: () => void;
  onCreate?: () => void;
}) {
  // As in the Mac app: a rounded band set in from the edges, faintly the status's own colour.
  const status = group.key.startsWith("status:") ? STATUSES[group.kind ?? 1] : undefined;
  const band = (
    <div
      className={`flex h-full items-center pr-[calc(var(--size-row-pad-r)-8px)] ${depth ? "border-b border-subtle pl-3" : "rounded-[10px] bg-group"}`}
      style={
        status && !depth
          ? {
              backgroundImage: `linear-gradient(90deg, color-mix(in srgb, var(--t-status-${status}) 8%, transparent), transparent 50%)`,
            }
          : undefined
      }
    >
      <button
        type="button"
        aria-expanded={!collapsed}
        onClick={onToggle}
        className="flex h-full min-w-0 flex-1 items-center pl-2.5 text-left"
      >
        <ChevronDown
          size={12}
          className={`text-fg-quaternary ${collapsed ? "-rotate-90" : ""}`}
          aria-hidden
        />
        <span className="ml-2 flex" aria-hidden>
          <HeadingIcon group={group} />
        </span>
        <span className="ml-2.5 truncate font-medium text-fg">{groupName(group)}</span>
        <span className="ml-2 text-fg-tertiary">{group.count}</span>
      </button>
      {onCreate && (
        <IconButton label={t("group.newIn", { group: groupName(group) })} onClick={onCreate}>
          <Plus size={14} />
        </IconButton>
      )}
    </div>
  );
  return <div className="h-full px-2 py-px">{band}</div>;
}
