/** The cycles of one team or of all: those running, those planned and those gone by. */

import { useQueries } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { Plus, RefreshCw, Settings2 } from "lucide-react";
import { useState } from "react";
import { errorMessage } from "@/api/errors";
import type { Cycle, DirectoryTeam } from "@/api/generated";
import { listCyclesOptions } from "@/api/generated/@tanstack/react-query.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { TeamMark } from "@/components/tracklet/logo";
import { ProgressBar } from "@/components/tracklet/progress";
import { Button } from "@/components/ui/button";
import { ProgressChart } from "@/features/insights/progress-chart";
import { type Tab, TabBar } from "@/features/issues/tab-bar";
import { percent } from "@/features/projects/status";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { formatDay, today } from "@/lib/dates";
import { CycleDialog } from "./cycle-dialog";
import { type CycleStatus, cycleStatus } from "./dates";

const SECTIONS: [CycleStatus, string, string][] = [
  ["current", t("cycles.current"), t("cycles.current")],
  ["upcoming", t("cycles.upcoming"), t("cycles.upcoming")],
  ["past", t("cycles.past"), t("cycles.done")],
];

export function CyclesPage({ teamKey }: { teamKey?: string }) {
  const { directory, lookups } = useWorkspace();
  const team = teamKey ? lookups.teamsByKey.get(teamKey.toUpperCase()) : undefined;
  if (teamKey && !team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title={t("team.notFound")} />
      </>
    );
  }
  const teams = team ? [team] : directory.teams;
  return <Cycles key={team?.id ?? "all"} team={team} teams={teams} />;
}

function Cycles({ team, teams }: { team?: DirectoryTeam; teams: DirectoryTeam[] }) {
  const { id: ws, slug, directory, me } = useWorkspace();
  const queries = useQueries({
    queries: teams.map((t) => listCyclesOptions({ path: { ws }, query: { team: t.id } })),
  });
  const [planning, setPlanning] = useState(false);
  const now = today();
  const cycles = queries.flatMap((q) => q.data ?? []);
  const loaded = queries.every((q) => !q.isPending);
  const error = queries.find((q) => q.error)?.error;
  // A new cycle belongs to a team: the one shown, else your first.
  const planned = team ?? teams.find((t) => t.member_ids.includes(me)) ?? teams[0];

  return (
    <>
      <PageHeader
        title={team ? t("cycles.teamTitle", { team: team.name }) : t("cycles.title")}
        crumbs={team ? [team.name, t("nav.cycles")] : [t("nav.cycles")]}
        actions={
          <>
            {team && directory.me.role >= 2 && (
              <Link
                to="/$slug/settings/automations"
                params={{ slug }}
                search={{ team: team.key }}
                className="flex h-7 items-center gap-1.5 rounded-full px-2.5 font-medium text-fg-tertiary hover:bg-popover-hover hover:text-fg"
              >
                <Settings2 size={14} />{" "}
                <span className="max-sm:sr-only">{t("cycles.automation")}</span>
              </Link>
            )}
            {planned && (
              <Button size="sm" variant="outline" onClick={() => setPlanning(true)}>
                <Plus /> <span className="max-sm:sr-only">{t("cycles.new")}</span>
              </Button>
            )}
          </>
        }
      />
      <TabBar
        tabs={[
          {
            label: t("cycles.allTeams"),
            icon: <RefreshCw size={13} />,
            selected: !team,
            link: { to: "/$slug/cycles", params: { slug } },
          },
          ...directory.teams.map(
            (t): Tab => ({
              label: t.key,
              icon: <TeamMark name={t.name} color={teamColor(t)} size={14} />,
              selected: t.id === team?.id,
              link: { to: "/$slug/team/$key/cycles", params: { slug, key: t.key } },
            }),
          ),
        ]}
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {error && <EmptyState title={t("cycles.loadFailed")}>{errorMessage(error)}</EmptyState>}
        {loaded && !error && cycles.length === 0 && (
          <EmptyState title={t("cycles.none")}>{t("cycles.noneHint")}</EmptyState>
        )}
        {SECTIONS.map(([status, title, pill]) => {
          const found = cycles
            .filter((c) => cycleStatus(c, now) === status)
            // Soonest first ahead; the latest first among those gone by.
            .sort((a, b) =>
              status === "past" ? b.starts_on - a.starts_on : a.starts_on - b.starts_on,
            );
          if (found.length === 0) return null;
          return (
            <section key={status} aria-label={title}>
              <h2 className="flex h-9 items-center gap-2 bg-group px-6 font-medium text-fg-secondary">
                {title} <span className="text-fg-tertiary">{found.length}</span>
              </h2>
              <ul>
                {found.map((cycle) => (
                  <CycleRow key={cycle.id} cycle={cycle} pill={pill} open={status === "current"} />
                ))}
              </ul>
            </section>
          );
        })}
      </div>
      {planning && planned && (
        <CycleDialog teamId={planned.id} onClose={() => setPlanning(false)} />
      )}
    </>
  );
}

function CycleRow({
  cycle,
  pill,
  open,
}: {
  cycle: Cycle;
  pill: string;
  /** The running cycle shows how it is going. */
  open: boolean;
}) {
  const { slug, lookups } = useWorkspace();
  const { done, total } = cycle.progress;
  const key = lookups.teams.get(cycle.team_id)?.key;
  return (
    <li className="px-2 py-px">
      <Link
        to="/$slug/cycle/$id"
        params={{ slug, id: cycle.id }}
        className="flex h-[54px] items-center gap-3 rounded-(--radius-item) px-4 hover:bg-row-hover max-sm:px-2"
      >
        <RefreshCw
          size={15}
          className={open ? "shrink-0 text-brand" : "shrink-0 text-fg-tertiary"}
          aria-hidden
        />
        <span className="flex w-56 min-w-0 flex-col max-sm:flex-1">
          <span className="truncate font-medium text-fg">
            {key} · {cycle.name}
          </span>
          <span className="truncate text-xs text-fg-meta">
            {formatDay(cycle.starts_on)} – {formatDay(cycle.ends_on)}
          </span>
        </span>
        <span className="rounded-full bg-control px-2 py-0.5 text-xs text-fg-secondary max-sm:hidden">
          {pill}
        </span>
        <span className="ml-auto shrink-0">
          <ProgressBar percent={percent(done, total)} />
        </span>
        <span className="w-20 shrink-0 text-right text-xs text-fg-tertiary max-sm:hidden">
          {t("cmd.issueCount", { count: total })}
        </span>
      </Link>
      {open && (
        <div className="flex gap-8 px-6 pt-1 pb-4 max-md:flex-col max-sm:px-3">
          <dl className="flex shrink-0 flex-col gap-2 text-xs">
            {(
              [
                [t("cycles.complete"), `${percent(done, total)}%`],
                [t("cycles.scope"), total],
                [t("cycles.started"), cycle.started],
                [t("cycles.completed"), done],
              ] as const
            ).map(([label, value]) => (
              <div key={label} className="flex w-32 justify-between">
                <dt className="text-fg-tertiary">{label}</dt>
                <dd className="font-medium text-fg tabular-nums">{value}</dd>
              </div>
            ))}
          </dl>
          <div className="min-w-0 max-w-2xl flex-1">
            <ProgressChart about={{ cycle: cycle.id }} />
          </div>
        </div>
      )}
    </li>
  );
}
