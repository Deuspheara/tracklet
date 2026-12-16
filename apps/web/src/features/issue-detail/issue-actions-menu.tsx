/** The "..." menu of an issue's page: the same menu as a right click, as on the desktop. */

import { Clipboard, MoreHorizontal, RotateCcw } from "lucide-react";
import { Fragment } from "react";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuShortcut,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useIssueCommands } from "@/features/issue-commands/commands";
import { copyCommands, menuGroups } from "@/features/issue-commands/menu";
import type { Subject } from "@/features/issue-commands/types";
import { t } from "@/i18n";

interface Props {
  subject: Subject;
  deleted: boolean;
  onRestore: () => void;
}

export function IssueActionsMenu(props: Props) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        aria-label={t("issue.actions")}
        className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
      >
        <MoreHorizontal size={16} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="max-h-(--available-height) w-56">
        <Items {...props} />
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function Items({ subject, deleted, onRestore }: Props) {
  const commands = useIssueCommands()(subject);
  return menuGroups(commands).map((group, i) => (
    <Fragment key={group[0]?.id}>
      {i > 0 && <DropdownMenuSeparator />}
      {group.map((command) => {
        if (command.id === "copy-link") {
          return (
            <DropdownMenuSub key="copy">
              <DropdownMenuSubTrigger>
                <Clipboard /> {t("common.copy")}
              </DropdownMenuSubTrigger>
              <DropdownMenuSubContent className="w-60">
                {copyCommands(commands).map((c) => (
                  <DropdownMenuItem key={c.id} onClick={c.run}>
                    {c.label}
                    {c.keys && (
                      <DropdownMenuShortcut aria-hidden>{c.keys.join("")}</DropdownMenuShortcut>
                    )}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuSubContent>
            </DropdownMenuSub>
          );
        }
        if (command.id === "delete" && deleted) {
          return (
            <DropdownMenuItem key="restore" onClick={onRestore}>
              <RotateCcw /> {t("issue.restoreIssue")}
            </DropdownMenuItem>
          );
        }
        return (
          <DropdownMenuItem
            key={command.id}
            variant={command.danger ? "destructive" : "default"}
            onClick={command.run}
          >
            <command.icon /> {command.menu ?? command.label}
            {command.keys && (
              <DropdownMenuShortcut aria-hidden>{command.keys.join("")}</DropdownMenuShortcut>
            )}
          </DropdownMenuItem>
        );
      })}
    </Fragment>
  ));
}
