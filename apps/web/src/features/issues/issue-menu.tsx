/**
 * The right-click menu of an issue, or of the ticked issues when it is one of them. One serves a
 * whole list or board: a menu for every row cost more than the rows.
 */

import type { BaseUIEvent } from "@base-ui/react/types";
import { Bell, CalendarRange, Clipboard, Link2, type LucideIcon, Pencil } from "lucide-react";
import { Fragment, type ReactElement, type SyntheticEvent, useState } from "react";
import type { IssueSummary } from "@/api/generated";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuShortcut,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "@/components/ui/context-menu";
import { useChoices } from "@/features/issue-commands/choices";
import { type IssueCommand, useIssueCommands } from "@/features/issue-commands/commands";
import { contextGroups, type Folder } from "@/features/issue-commands/menu";
import { openPick } from "@/features/issue-commands/pick-store";
import { isSearchPick, type ListPick, type Subject } from "@/features/issue-commands/types";
import { t } from "@/i18n";

export function IssueMenu({
  issuesAt,
  children,
}: {
  /** What a right click on this issue acts on; `null` for one that is not there. */
  issuesAt: (issue: string) => IssueSummary[] | null;
  /** The list or board, whose issues are marked `data-issue-menu`. */
  children: ReactElement;
}) {
  const [at, setAt] = useState<string | null>(null);
  const issues = at ? issuesAt(at) : null;
  /** Note which issue was pressed; anywhere else the menu stays out of the way. */
  const press = (event: BaseUIEvent<SyntheticEvent>) => {
    const target = event.target as Element;
    // What a portal holds bubbles here too, without being on the list.
    const row = event.currentTarget.contains(target) && target.closest("[data-issue-menu]");
    const issue = row ? row.getAttribute("data-issue-menu") : null;
    if (issue) setAt(issue);
    else event.preventBaseUIHandler();
  };
  return (
    <ContextMenu>
      <ContextMenuTrigger render={children} onContextMenu={press} onTouchStart={press} />
      {issues && (
        <ContextMenuContent className="max-h-(--available-height) w-56">
          <Items subject={{ issues, place: "list" }} />
        </ContextMenuContent>
      )}
    </ContextMenu>
  );
}

/** Drawn only while the menu is open, so that a long list does not build one per row. */
function Items({ subject }: { subject: Subject }) {
  const commands = useIssueCommands()(subject);
  const { length } = subject.issues;
  return (
    <>
      {length > 1 && (
        <p className="px-2 py-1 text-xs text-fg-tertiary">
          {t("bulk.issuesSelected", { count: length })}
        </p>
      )}
      {contextGroups(commands).map((group, i) => (
        <Fragment key={group.map((e) => ("folder" in e ? e.folder : e.id)).join()}>
          {i > 0 && <ContextMenuSeparator />}
          {group.map((entry) => {
            if (!("folder" in entry)) {
              return <Command key={entry.id} command={entry} issues={subject.issues} />;
            }
            const { icon: Icon, label } = FOLDERS[entry.folder];
            return (
              <ContextMenuSub key={entry.folder}>
                <ContextMenuSubTrigger>
                  <Icon size={14} />
                  <span className="flex-1 truncate">{label()}</span>
                </ContextMenuSubTrigger>
                <ContextMenuSubContent className="w-60">
                  {entry.commands.map((command) => (
                    <Command key={command.id} command={command} issues={subject.issues} />
                  ))}
                </ContextMenuSubContent>
              </ContextMenuSub>
            );
          })}
        </Fragment>
      ))}
    </>
  );
}

const FOLDERS: Record<Folder, { icon: LucideIcon; label: () => string }> = {
  change: { icon: Pencil, label: () => t("menu.change") },
  plan: { icon: CalendarRange, label: () => t("menu.plan") },
  link: { icon: Link2, label: () => t("menu.link") },
  follow: { icon: Bell, label: () => t("menu.follow") },
  copy: { icon: Clipboard, label: () => t("menu.copyExport") },
};

/** One command of the menu: an action, or a choice made in a level of its own. */
function Command({ command, issues }: { command: IssueCommand; issues: IssueSummary[] }) {
  const name = command.menu ?? command.label;
  const { pick } = command;
  if (pick && !isSearchPick(pick)) {
    return (
      <ContextMenuSub>
        <ContextMenuSubTrigger>
          <command.icon size={14} />
          {/* Takes the room, so that the key stands by the arrow. */}
          <span className="flex-1 truncate">{name.replace("…", "")}</span>
          <Shortcut keys={command.keys} />
        </ContextMenuSubTrigger>
        <ContextMenuSubContent className="max-h-80 w-56">
          <Submenu pick={pick} issues={issues} />
        </ContextMenuSubContent>
      </ContextMenuSub>
    );
  }
  return (
    <ContextMenuItem variant={command.danger ? "destructive" : "default"} onClick={command.run}>
      <command.icon size={14} />
      {name}
      <Shortcut keys={command.keys} />
    </ContextMenuItem>
  );
}

/** The command's key, for the eye: it is not part of the item's name. */
function Shortcut({ keys }: { keys?: string[] }) {
  return keys && <ContextMenuShortcut aria-hidden>{keys.join("")}</ContextMenuShortcut>;
}

function Submenu({ pick, issues }: { pick: ListPick; issues: IssueSummary[] }) {
  const choices = useChoices(pick, issues);
  return (
    <>
      {choices.options.length === 0 && (
        <ContextMenuItem disabled>{t("menu.nothing")}</ContextMenuItem>
      )}
      {choices.options.map((option) => (
        <ContextMenuItem key={option.id} onClick={() => void choices.choose(option.id)}>
          {option.icon}
          <span className="truncate">{option.label}</span>
          {choices.selected.includes(option.id) && (
            <span className="ml-auto text-fg-tertiary" role="img" aria-label={t("menu.chosen")}>
              ✓
            </span>
          )}
        </ContextMenuItem>
      ))}
      {pick === "due" && (
        <ContextMenuItem onClick={() => openPick("due", issues)}>
          {t("menu.anotherDate")}
        </ContextMenuItem>
      )}
    </>
  );
}
