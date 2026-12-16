/** "To review": what agents ask to do and what waits in the teams' triage, in one place. */

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Bot, ChevronDown, ChevronRight } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { getReviewOptions } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { adminQueries } from "@/features/settings/admin-api";
import type { Approval } from "@/features/settings/agents/words";
import { PageHeader } from "@/features/shell/page-header";
import { TriageList } from "@/features/triage/triage-list";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { ApprovalRows } from "./approval-rows";

export function ReviewPage({
  teamKey,
  onTeam,
}: {
  teamKey: string | undefined;
  onTeam: (key: string | undefined) => void;
}) {
  const { id: ws, lookups } = useWorkspace();
  const client = useQueryClient();
  const [snoozed, setSnoozed] = useState(false);
  const [folded, setFolded] = useState(false);
  const team = teamKey ? lookups.teamsByKey.get(teamKey.toUpperCase()) : undefined;
  const query = useQuery(getReviewOptions({ path: { ws }, query: { team: team?.id, snoozed } }));
  const items = query.data?.items ?? [];
  const approvals = items.flatMap((i) => (i.kind === "approval" ? [i.approval as Approval] : []));
  const waiting = items.flatMap((i) => (i.kind === "triage" ? [i.waiting] : []));
  const counts = new Map(query.data?.teams.map((each) => [each.id, each.count]));
  // How many rows one batch may cover is a workspace setting.
  const agents = useQuery({ ...adminQueries.agents(ws), enabled: approvals.length > 0 });
  const decided = () =>
    void client.invalidateQueries({ queryKey: [{ _id: "getReview", path: { ws } }] });
  return (
    <>
      <PageHeader crumbs={[t("review.title")]} />
      <div className="flex flex-wrap items-center gap-2 px-5 py-2 max-sm:px-3">
        {(snoozed || !!query.data?.snoozed) && (
          <button
            type="button"
            aria-pressed={snoozed}
            onClick={() => setSnoozed(!snoozed)}
            className="ui-button flex h-7 items-center rounded-md border border-strong px-2.5 font-medium text-fg-tertiary aria-pressed:bg-control-active aria-pressed:text-fg"
          >
            {snoozed
              ? t("triage.hideSnoozed")
              : t("triage.showSnoozed", { count: query.data?.snoozed ?? 0 })}
          </button>
        )}
        <DropdownMenu>
          <DropdownMenuTrigger
            aria-label={`${t("review.team")}: ${team?.name ?? t("review.allTeams")}`}
            className="ui-button flex h-7 items-center gap-1.5 rounded-full border border-strong bg-control px-2.5 font-medium text-fg-secondary"
          >
            {team?.name ?? t("review.allTeams")}
            <ChevronDown size={14} aria-hidden="true" />
          </DropdownMenuTrigger>
          <DropdownMenuContent className="w-52">
            <DropdownMenuRadioGroup
              value={team?.key ?? ""}
              onValueChange={(key: string) => onTeam(key || undefined)}
            >
              <DropdownMenuRadioItem value="">{t("review.allTeams")}</DropdownMenuRadioItem>
              {[...lookups.teamsByKey.values()].map((each) => (
                <DropdownMenuRadioItem key={each.id} value={each.key}>
                  {each.name}
                  {counts.has(each.id) ? ` (${counts.get(each.id)})` : ""}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </DropdownMenuContent>
        </DropdownMenu>
      </div>
      <div className="min-h-0 flex-1 overflow-y-auto">
        {query.error && (
          <EmptyState title={t("review.loadFailed")}>{errorMessage(query.error)}</EmptyState>
        )}
        {query.data && items.length === 0 && (
          <EmptyState title={t("review.empty")}>{t("review.emptyHint")}</EmptyState>
        )}
        {approvals.length > 0 && (
          <section aria-label={t("review.agents")} className="pb-3">
            <h2 className="m-0">
              <button
                type="button"
                aria-expanded={!folded}
                onClick={() => setFolded(!folded)}
                className="ui-button mx-2 my-px flex h-9 w-[calc(100%-1rem)] items-center gap-2 rounded-(--radius-item) bg-group px-2.5 font-medium text-fg"
              >
                <ChevronRight
                  size={16}
                  aria-hidden="true"
                  className={`text-fg-quaternary ${folded ? "" : "rotate-90"}`}
                />
                <Bot size={16} aria-hidden="true" className="text-fg-tertiary" />
                {t("review.agents")}
                <span className="text-fg-tertiary">{approvals.length}</span>
              </button>
            </h2>
            {!folded && (
              <ApprovalRows
                approvals={approvals}
                batch={agents.data?.settings.batch ?? 0}
                onDecided={decided}
              />
            )}
          </section>
        )}
        {waiting.length > 0 && (
          <>
            <h2 className="px-5 pt-2 font-medium text-fg">{t("triage.waiting")}</h2>
            <TriageList waiting={waiting} />
          </>
        )}
      </div>
    </>
  );
}
