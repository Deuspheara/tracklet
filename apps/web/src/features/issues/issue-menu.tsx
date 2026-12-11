/** The right-click menu of an issue, or of the ticked issues when it is one of them. */

import { Clipboard } from "lucide-react";
import { Fragment, type ReactElement } from "react";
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
import { useIssueCommands } from "@/features/issue-commands/commands";
import { copyCommands, menuGroups } from "@/features/issue-commands/menu";
import { openPick } from "@/features/issue-commands/pick-store";
import { isSearchPick, type ListPick, type Subject } from "@/features/issue-commands/types";
import { t } from "@/i18n";

export function IssueMenu({
  issues,
  children,
}: {
  /** What the menu acts on. */
  issues: IssueSummary[];
  /** The element that is right-clicked. */
  children: ReactElement;
}) {
  return (
    <ContextMenu>
      <ContextMenuTrigger render={children} />
      <ContextMenuContent className="max-h-(--available-height) w-56">
        <Items subject={{ issues, place: "list" }} />
      </ContextMenuContent>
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
      {menuGroups(commands).map((group, i) => (
        <Fragment key={group[0]?.id}>
          {i > 0 && <ContextMenuSeparator />}
          {group.map((command) => {
            const name = command.menu ?? command.label;
            if (command.id === "copy-link") {
              return (
                <ContextMenuSub key="copy">
                  <ContextMenuSubTrigger>
                    <Clipboard size={14} />
                    {t("common.copy")}
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="w-60">
                    {copyCommands(commands).map((c) => (
                      <ContextMenuItem key={c.id} onClick={c.run}>
                        {c.label}
                        <Shortcut keys={c.keys} />
                      </ContextMenuItem>
                    ))}
                  </ContextMenuSubContent>
                </ContextMenuSub>
              );
            }
            const { pick } = command;
            if (pick && !isSearchPick(pick)) {
              return (
                <ContextMenuSub key={command.id}>
                  <ContextMenuSubTrigger>
                    <command.icon size={14} />
                    {/* Takes the room, so that the key stands by the arrow. */}
                    <span className="flex-1 truncate">{name.replace("…", "")}</span>
                    <Shortcut keys={command.keys} />
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="max-h-80 w-56">
                    <Submenu pick={pick} issues={subject.issues} />
                  </ContextMenuSubContent>
                </ContextMenuSub>
              );
            }
            return (
              <ContextMenuItem
                key={command.id}
                variant={command.danger ? "destructive" : "default"}
                onClick={command.run}
              >
                <command.icon size={14} />
                {name}
                <Shortcut keys={command.keys} />
              </ContextMenuItem>
            );
          })}
        </Fragment>
      ))}
    </>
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
