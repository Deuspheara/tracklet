/** "To review": what agents ask to do and what waits in the teams' triage, in one place. */

import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { getReviewOptions } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { List, Section } from "@/components/tracklet/page";
import { adminQueries } from "@/features/settings/admin-api";
import { ApprovalCard } from "@/features/settings/agents/approval-card";
import type { Approval } from "@/features/settings/agents/words";
import { PageHeader } from "@/features/shell/page-header";
import { TriageList } from "@/features/triage/triage-list";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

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
      <PageHeader
        crumbs={[t("review.title")]}
        actions={
          <>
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
            <select
              aria-label={t("review.team")}
              value={team?.key ?? ""}
              onChange={(e) => onTeam(e.target.value || undefined)}
              className="ui-button h-7 rounded-md border border-strong bg-control px-2 text-fg"
            >
              <option value="">{t("review.allTeams")}</option>
              {[...lookups.teamsByKey.values()].map((each) => (
                <option key={each.id} value={each.key}>
                  {each.name}
                  {counts.has(each.id) ? ` (${counts.get(each.id)})` : ""}
                </option>
              ))}
            </select>
          </>
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {query.error && (
          <EmptyState title={t("review.loadFailed")}>{errorMessage(query.error)}</EmptyState>
        )}
        {query.data && items.length === 0 && (
          <EmptyState title={t("review.empty")}>{t("review.emptyHint")}</EmptyState>
        )}
        {approvals.length > 0 && (
          <div className="px-5 py-4">
            <Section title={t("review.agents")}>
              <List empty={t("review.empty")}>
                {approvals.map((approval) => (
                  <ApprovalCard
                    key={approval.id}
                    approval={approval}
                    batch={agents.data?.settings.batch ?? 0}
                    onDecided={decided}
                  />
                ))}
              </List>
            </Section>
          </div>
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
