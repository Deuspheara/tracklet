/** The issues waiting to be accepted into a team. */

import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import { listTriageOptions } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { TriageList } from "./triage-list";

export function TriagePage({ teamKey }: { teamKey: string }) {
  const { lookups } = useWorkspace();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title={t("team.notFound")} />
      </>
    );
  }
  return <Queue key={team.id} teamId={team.id} name={team.name} />;
}

function Queue({ teamId, name }: { teamId: string; name: string }) {
  const { id: ws } = useWorkspace();
  const [snoozed, setSnoozed] = useState(false);
  const query = useQuery(listTriageOptions({ path: { ws, team: teamId }, query: { snoozed } }));
  const waiting = query.data?.waiting ?? [];

  return (
    <>
      <PageHeader
        title={t("triage.title", { team: name })}
        crumbs={[name, t("nav.triage")]}
        actions={
          (snoozed || !!query.data?.snoozed) && (
            <button
              type="button"
              aria-pressed={snoozed}
              onClick={() => setSnoozed(!snoozed)}
              className="flex h-7 items-center rounded-md border border-strong px-2.5 font-medium text-fg-tertiary aria-pressed:bg-control-active aria-pressed:text-fg"
            >
              {snoozed
                ? t("triage.hideSnoozed")
                : t("triage.showSnoozed", { count: query.data?.snoozed ?? 0 })}
            </button>
          )
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {query.error && (
          <EmptyState title={t("triage.loadFailed")}>{errorMessage(query.error)}</EmptyState>
        )}
        {query.data && !query.data.enabled && (
          <EmptyState title={t("triage.off")}>{t("triage.offHint")}</EmptyState>
        )}
        {query.data?.enabled && waiting.length === 0 && (
          <EmptyState title={t("triage.empty")}>{t("triage.emptyHint")}</EmptyState>
        )}
        <TriageList waiting={waiting} />
      </div>
    </>
  );
}
