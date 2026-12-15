/** ⌘K: go somewhere, do something, or find an issue. */

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Command as CommandPrimitive } from "cmdk";
import { useState } from "react";
import { listIssuesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Kbd } from "@/components/tracklet/kbd";
import { StatusIcon } from "@/components/tracklet/status-icon";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandItem,
  CommandList,
} from "@/components/ui/command";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useAppCommands } from "@/features/commands/app-commands";
import { useShownCommands } from "@/features/commands/store";
import type { Command as AppCommand } from "@/features/commands/types";
import { useIssueCommands } from "@/features/issue-commands/commands";
import { useSubject } from "@/features/issue-commands/subject";
import { RECENT_FIRST } from "@/features/issues/display/model";
import { matches } from "@/features/search/matches";
import { useShell } from "@/features/shell/shell-state";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { useDebounced } from "@/lib/use-debounced";

const SEARCH_PAUSE_MS = 150;

export function CommandPalette({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        showCloseButton={false}
        className="top-[18vh] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-(--size-palette-w)"
      >
        <DialogTitle className="sr-only">{t("commands.menu")}</DialogTitle>
        {open && <Palette close={() => onOpenChange(false)} />}
      </DialogContent>
    </Dialog>
  );
}

function Palette({ close }: { close: () => void }) {
  const { id: ws, slug, lookups } = useWorkspace();
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  // The server reads every issue for a search: ask once the typing pauses, not at every letter.
  const words = useDebounced(query.trim(), SEARCH_PAUSE_MS);
  const search = useQuery({
    ...listIssuesOptions({ path: { ws }, query: { q: words, limit: 20, display: RECENT_FIRST } }),
    enabled: words.length > 1,
    placeholderData: keepPreviousData,
  });
  const issues = words.length > 1 ? (search.data?.items ?? []) : [];

  // What the screen behind the menu shows: its commands come first.
  const subject = useSubject();
  const commandsFor = useIssueCommands();
  const [first] = subject?.issues ?? [];
  const about = subject ? commandsFor(subject).filter((c) => matches(c.label, query)) : [];

  const shown = useShownCommands();
  const app = useAppCommands(useShell());
  // What the screen offers comes before what is offered everywhere.
  const listed = (commands: AppCommand[]) =>
    commands.filter((c) => !c.hidden && matches(c.label, query));
  const here = listed(shown);
  const anywhere = listed(app);
  const run = (action: () => void) => {
    close();
    action();
  };

  return (
    // The server finds the issues and `matches` the actions, so cmdk filters nothing itself.
    <Command shouldFilter={false} className="p-0" label={t("commands.menu")}>
      <CommandPrimitive.Input
        autoFocus
        value={query}
        onValueChange={setQuery}
        placeholder={t("commands.palette.placeholder")}
        className="h-14 w-full border-b border-subtle bg-transparent px-5 text-title outline-none placeholder:text-fg-quaternary"
      />
      <CommandList className="max-h-[50vh] p-1">
        <CommandEmpty className="py-8 text-center text-fg-tertiary">
          {search.isFetching ? t("pick.searching") : t("pick.nothing")}
        </CommandEmpty>
        {about.length > 0 && (
          <CommandGroup
            heading={
              subject?.issues.length === 1
                ? `${first?.identifier} ${first?.title}`
                : t("cmd.issueCount", { count: subject?.issues.length ?? 0 })
            }
          >
            {about.map((command) => (
              <CommandItem
                key={command.id}
                value={`issue:${command.id}`}
                className="h-10"
                onSelect={() => run(command.run)}
              >
                <command.icon />
                <span>{command.label}</span>
                <Keys keys={command.keys} />
              </CommandItem>
            ))}
          </CommandGroup>
        )}
        {issues.length > 0 && (
          <CommandGroup heading={t("nav.issues")}>
            {issues.map((issue) => (
              <CommandItem
                key={issue.id}
                value={issue.id}
                className="h-10"
                onSelect={() =>
                  run(
                    () =>
                      void navigate({
                        to: "/$slug/issue/$identifier",
                        params: { slug, identifier: issue.identifier },
                      }),
                  )
                }
              >
                <StatusIcon kind={lookups.states.get(issue.state_id)?.kind ?? 1} />
                <span className="font-mono text-xs text-fg-meta">{issue.identifier}</span>
                <span className="truncate">{issue.title}</span>
              </CommandItem>
            ))}
          </CommandGroup>
        )}
        {here.length > 0 && (
          <CommandGroup heading={t("commands.palette.thisPage")}>
            {here.map((command) => (
              <Row key={command.id} command={command} onSelect={() => run(command.run)} />
            ))}
          </CommandGroup>
        )}
        <CommandGroup>
          {anywhere.map((command) => (
            <Row key={command.id} command={command} onSelect={() => run(command.run)} />
          ))}
        </CommandGroup>
      </CommandList>
    </Command>
  );
}

function Row({ command, onSelect }: { command: AppCommand; onSelect: () => void }) {
  return (
    <CommandItem value={command.id} className="h-10" onSelect={onSelect}>
      {command.icon && <command.icon />}
      <span>{command.label}</span>
      <Keys keys={command.keys} />
    </CommandItem>
  );
}

function Keys({ keys }: { keys?: string[] }) {
  return (
    keys && (
      <span data-slot="command-shortcut" className="ml-auto flex gap-1">
        {keys.map((k) => (
          <Kbd key={k}>{k}</Kbd>
        ))}
      </span>
    )
  );
}
