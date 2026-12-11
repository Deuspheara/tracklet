/** A dialog that finds one issue by its words or identifier. */

import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { Command as CommandPrimitive } from "cmdk";
import { useDeferredValue, useState } from "react";
import type { IssueSummary } from "@/api/generated";
import { listIssuesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { Command, CommandEmpty, CommandItem, CommandList } from "@/components/ui/command";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { RECENT_FIRST } from "../display/model";

export interface IssueSearchProps {
  /** What is being chosen, such as "Blocked by". */
  title: string;
  /** Search only this team's issues. */
  teamId?: string;
  /** Issues that cannot be chosen, by id. */
  exclude: string[];
  onPick: (issue: IssueSummary) => void;
  onClose: () => void;
}

export function IssueSearchDialog(props: IssueSearchProps) {
  return (
    <Dialog open onOpenChange={(open) => !open && props.onClose()}>
      <DialogContent
        showCloseButton={false}
        className="top-[18vh] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-(--size-palette-w)"
      >
        <DialogTitle className="sr-only">{props.title}</DialogTitle>
        <Search {...props} />
      </DialogContent>
    </Dialog>
  );
}

function Search({ title, teamId, exclude, onPick, onClose }: IssueSearchProps) {
  const { id: ws, lookups } = useWorkspace();
  const [query, setQuery] = useState("");
  const words = useDeferredValue(query.trim());
  // Before anything is typed: what changed last.
  const search = useQuery({
    ...listIssuesOptions({
      path: { ws },
      query: { q: words || undefined, team: teamId, limit: 20, display: RECENT_FIRST },
    }),
    placeholderData: keepPreviousData,
  });
  const issues = (search.data?.items ?? []).filter((issue) => !exclude.includes(issue.id));

  return (
    <Command shouldFilter={false} className="p-0" label={title}>
      <CommandPrimitive.Input
        autoFocus
        value={query}
        onValueChange={setQuery}
        placeholder={`${title}...`}
        className="h-14 w-full border-b border-subtle bg-transparent px-5 text-title outline-none placeholder:text-fg-quaternary"
      />
      <CommandList className="max-h-[50vh] p-1">
        <CommandEmpty className="py-8 text-center text-fg-tertiary">
          {search.isFetching ? t("pick.searching") : t("pick.noIssue")}
        </CommandEmpty>
        {issues.map((issue) => (
          <CommandItem
            key={issue.id}
            value={issue.id}
            className="h-10"
            onSelect={() => {
              onPick(issue);
              onClose();
            }}
          >
            <StatusIcon kind={lookups.states.get(issue.state_id)?.kind ?? 1} />
            <span className="font-mono text-xs text-fg-meta">{issue.identifier}</span>
            <span className="truncate">{issue.title}</span>
          </CommandItem>
        ))}
      </CommandList>
    </Command>
  );
}
