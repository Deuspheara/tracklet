/** Who did what, and Undo where the server says it can still be taken back. */

import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import type { Entry } from "@/api/generated";
import { undoJournalMutation } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar } from "@/components/tracklet/avatar";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Segmented } from "@/components/tracklet/segmented";
import { Button } from "@/components/ui/button";
import { SessionRecap } from "@/features/agent/session-recap";
import { signatureWords } from "@/features/agent/signed";
import { describeChange } from "@/features/issue-detail/feed";
import { adminQueries } from "@/features/settings/admin-api";
import { going } from "@/features/settings/agents/words";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ago } from "@/lib/dates";
import { cn } from "@/lib/utils";
import { journalOptions, type Who } from "./api";

type Why = NonNullable<Entry["undo"]["why"]>;

const REASONS: Record<Why, string> = {
  changed_since: t("journal.why.changedSince"),
  touched_by_others: t("journal.why.touched"),
  not_reversible: t("journal.why.notReversible"),
  no_right: t("journal.why.noRight"),
};

function said(entry: Entry): string {
  if (entry.change) {
    const { from, to } = entry.change;
    return describeChange({ ...entry.change, from: from ?? null, to: to ?? null });
  }
  if (entry.kind === "comment")
    return t("more.activity.commented", { comment: entry.comment ?? "" });
  return t("journal.created");
}

export function Journal({
  who,
  onWho,
  mine,
  onMine,
}: {
  who: Who;
  onWho: (who: Who) => void;
  mine: boolean;
  /** Absent where the list is already only about your issues. */
  onMine?: (mine: boolean) => void;
}) {
  const { id: ws } = useWorkspace();
  const query = useInfiniteQuery(journalOptions(ws, who, mine));
  const entries = query.data?.pages.flatMap((page) => page.items);
  // The newest line of each session carries its recap.
  const heads = new Map<string, Entry>();
  for (const entry of entries ?? [])
    if (entry.run_id && !heads.has(entry.run_id)) heads.set(entry.run_id, entry);
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex flex-wrap items-center gap-2 px-6 py-2 max-sm:px-3">
        <Segmented
          label={t("journal.who")}
          value={who}
          options={[
            { value: "all", label: t("journal.who.all") },
            { value: "people", label: t("journal.who.people") },
            { value: "agents", label: t("journal.who.agents") },
          ]}
          onChange={onWho}
        />
        {onMine && (
          <Segmented
            label={t("journal.scope")}
            value={mine ? "mine" : "every"}
            options={[
              { value: "every", label: t("journal.scope.every") },
              { value: "mine", label: t("nav.myIssues") },
            ]}
            onChange={(scope) => onMine(scope === "mine")}
          />
        )}
      </div>
      {query.error && !entries ? (
        <EmptyState title={t("more.activity.loadFailed")}>{errorMessage(query.error)}</EmptyState>
      ) : entries?.length === 0 ? (
        <EmptyState title={t("more.activity.empty")} />
      ) : (
        <div className="min-h-0 flex-1 overflow-y-auto">
          <ol aria-label={t("issue.activity")} className="divide-y divide-panel">
            {entries?.map((entry) => (
              <Line
                key={`${entry.kind}:${entry.id}`}
                entry={entry}
                head={!!entry.run_id && heads.get(entry.run_id) === entry}
              />
            ))}
          </ol>
          {query.hasNextPage && (
            <div className="flex justify-center p-3">
              <Button
                variant="outline"
                disabled={query.isFetchingNextPage}
                onClick={() => void query.fetchNextPage()}
              >
                {t("journal.more")}
              </Button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

/** The recap of a session, where the reader may see it: otherwise nothing. */
function GroupRecap({ run }: { run: string }) {
  const { id: ws } = useWorkspace();
  const { data } = useQuery({ ...adminQueries.agentRun(ws, run), retry: false });
  if (!data || going(data)) return null;
  return <SessionRecap recap={data.recap} />;
}

function Line({ entry, head }: { entry: Entry; head: boolean }) {
  const { id: ws, slug } = useWorkspace();
  const client = useQueryClient();
  const undo = useMutation({
    ...undoJournalMutation(),
    onSuccess: () =>
      toast.success(entry.kind === "created" ? t("journal.trashed") : t("journal.undone")),
    onError: (error) => toast.error(errorMessage(error)),
    // Also after a refusal: the line then says why.
    onSettled: () => client.invalidateQueries({ queryKey: [{ path: { ws } }] }),
  });
  const { can, why } = entry.undo;
  const through = entry.actor.type === "agent" ? (entry.via ?? t("journal.agent")) : entry.via;
  const signed = signatureWords(entry.signature);
  // Said on most lines, so it shows only on hover or keyboard focus. Screen readers always get it.
  const quiet = why === "not_reversible";
  return (
    <li className="group/line flex flex-wrap items-center gap-x-3 gap-y-1 px-6 py-2.5 max-sm:px-3">
      {head && entry.run_id && <GroupRecap run={entry.run_id} />}
      <Avatar name={entry.actor.name} />
      <div className="flex min-w-0 flex-1 basis-52 flex-col">
        <Link
          to="/$slug/issue/$identifier"
          params={{ slug, identifier: entry.issue.identifier }}
          className="truncate hover:underline"
        >
          <span className="font-mono text-xs text-fg-meta">{entry.issue.identifier}</span>{" "}
          <span className="font-medium text-fg">{entry.issue.title}</span>
        </Link>
        <p className="break-words text-fg-tertiary">
          <span className="text-fg-secondary">{entry.actor.name}</span>
          {through && (
            <span className="mx-1 rounded-full border border-strong px-1.5 text-xs">{through}</span>
          )}{" "}
          {said(entry)} <span className="whitespace-nowrap text-xs">· {ago(entry.at)}</span>
        </p>
        {signed && <p className="break-words text-xs text-fg-tertiary">{signed}</p>}
      </div>
      <div className="ml-auto flex flex-wrap items-center justify-end gap-2">
        {why && (
          <span
            className={cn(
              "text-xs text-fg-tertiary",
              quiet && "opacity-0 group-focus-within/line:opacity-100 group-hover/line:opacity-100",
            )}
          >
            {REASONS[why]}
          </span>
        )}
        {why !== "not_reversible" && (
          <Button
            size="sm"
            variant="outline"
            aria-label={t("journal.undoOn", { identifier: entry.issue.identifier })}
            disabled={!can || undo.isPending}
            onClick={() => undo.mutate({ path: { ws, entry: entry.id } })}
          >
            {t("common.undo")}
          </Button>
        )}
      </div>
    </li>
  );
}
