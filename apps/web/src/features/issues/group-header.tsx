import { ChevronDown, Plus } from "lucide-react";
import type { IssueGroup } from "@/api/generated";
import { IconButton } from "@/components/tracklet/icon-button";
import { t } from "@/i18n";
import { groupName, HeadingIcon } from "./heading";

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
  return (
    <div
      className={`flex h-full items-center pr-(--size-row-pad-r) ${depth ? "border-b border-subtle pl-5" : "bg-group"}`}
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
}
