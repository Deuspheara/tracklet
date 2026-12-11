import { useQuery } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Box } from "lucide-react";
import { useMemo } from "react";
import { errorMessage } from "@/api/errors";
import type { Project } from "@/api/generated";
import { listProjectsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { Avatar, NoAvatar } from "@/components/tracklet/avatar";
import { type Column, DataTable } from "@/components/tracklet/data-table";
import { EmptyState } from "@/components/tracklet/empty-state";
import { PriorityIcon } from "@/components/tracklet/priority-icon";
import { ProgressBar } from "@/components/tracklet/progress";
import { StatusIcon } from "@/components/tracklet/status-icon";
import { ProjectIcon } from "@/features/avatars/icons";
import { workspaceLabelOptions } from "@/features/issues/pickers/options";
import { type Tab, TabBar } from "@/features/issues/tab-bar";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import type { Lookups } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { formatDay } from "@/lib/dates";
import { type Arrangement, arranged, grouping, isFiltered } from "./arrange";
import { ArrangeBar, useDependencies } from "./arrange-bar";
import { CreateProject } from "./create-project";
import { HealthLabel } from "./health-label";
import { PROJECT_STATUS, percent } from "./status";
import { Timeline } from "./timeline/timeline";

const columns = (slug: string, lookups: Lookups): Column<Project>[] => [
  {
    accessorKey: "name",
    header: t("common.name"),
    cell: ({ row }) => (
      <Link
        to="/$slug/project/$id/overview"
        params={{ slug, id: row.original.id }}
        className="flex items-center gap-2.5 font-medium text-fg"
      >
        <ProjectIcon project={row.original} size={16} />
        {row.original.name}
      </Link>
    ),
  },
  {
    accessorKey: "health",
    header: t("projects.health"),
    cell: ({ row }) =>
      row.original.health ? (
        <HealthLabel health={row.original.health} />
      ) : (
        <span className="text-fg-tertiary">{t("projects.noUpdates")}</span>
      ),
  },
  {
    accessorKey: "priority",
    header: t("field.priority"),
    cell: ({ row }) => <PriorityIcon priority={row.original.priority} />,
  },
  {
    id: "lead",
    accessorFn: (p) => (p.lead_id ? (lookups.users.get(p.lead_id)?.name ?? "") : ""),
    header: t("projects.lead"),
    cell: ({ getValue }) => {
      const name = getValue<string>();
      return name ? <Avatar name={name} /> : <NoAvatar />;
    },
  },
  {
    id: "target",
    accessorFn: (p) => p.target_on ?? Number.MAX_SAFE_INTEGER,
    header: t("projects.target"),
    cell: ({ row }) => (
      <span className="text-fg-meta">
        {row.original.target_on != null ? formatDay(row.original.target_on) : "—"}
      </span>
    ),
  },
  {
    id: "progress",
    accessorFn: (p) => percent(p.progress.done, p.progress.total),
    header: t("projects.progress"),
    cell: ({ getValue }) => <ProgressBar percent={getValue<number>()} />,
  },
  {
    id: "status",
    accessorFn: (p) => PROJECT_STATUS[p.status].label,
    header: t("field.status"),
    cell: ({ row }) => {
      const status = PROJECT_STATUS[row.original.status];
      return (
        <span className="flex items-center gap-2 whitespace-nowrap">
          <StatusIcon kind={status.kind} />
          {status.label}
        </span>
      );
    },
  },
];

export function ProjectsPage({
  teamKey,
  timeline = false,
  arrange,
}: {
  teamKey?: string;
  /** Show them along time rather than as a table. */
  timeline?: boolean;
  arrange: Arrangement;
}) {
  const { id: ws, slug, directory, lookups } = useWorkspace();
  const query = useQuery(listProjectsOptions({ path: { ws } }));
  const navigate = useNavigate();
  const team = teamKey ? lookups.teamsByKey.get(teamKey.toUpperCase()) : undefined;
  const dependencies = useDependencies();
  const ofTeam = useMemo(
    () => (query.data ?? []).filter((p) => !team || p.team_ids.includes(team.id)),
    [query.data, team],
  );
  const shown = arranged(ofTeam, arrange, dependencies);
  const by = arrange.group ?? "status";
  const groups =
    by === "none"
      ? undefined
      : grouping(
          by,
          workspaceLabelOptions(directory).map((l) => ({ id: l.id, name: l.label })),
        );
  const defined = useMemo(() => columns(slug, lookups), [slug, lookups]);

  return (
    <>
      <PageHeader
        title={team ? t("projects.teamTitle", { team: team.name }) : t("projects.title")}
        crumbs={team ? [team.name, t("projects.title")] : [t("projects.title")]}
        actions={
          <>
            <fieldset className="flex h-7 items-center rounded-md border border-strong p-px">
              <legend className="sr-only">{t("projects.layout")}</legend>
              {[false, true].map((on) => (
                <button
                  key={String(on)}
                  type="button"
                  aria-pressed={on === timeline}
                  onClick={() =>
                    void navigate({
                      to: "/$slug/projects",
                      params: { slug },
                      search: { ...arrange, team: teamKey, view: on ? "timeline" : undefined },
                    })
                  }
                  className="flex h-full items-center rounded-[5px] px-2 font-medium text-fg-tertiary aria-pressed:bg-control-active aria-pressed:text-fg"
                >
                  {on ? t("projects.timeline") : t("projects.table")}
                </button>
              ))}
            </fieldset>
            <CreateProject teamId={team?.id} />
          </>
        }
      />
      <TabBar
        tabs={[
          {
            label: t("projects.all"),
            icon: <Box size={13} />,
            selected: !team,
            link: {
              to: "/$slug/projects",
              params: { slug },
              search: { ...arrange, view: timeline ? "timeline" : undefined },
            },
          },
          ...directory.teams.map(
            (other): Tab => ({
              label: other.key,
              icon: <Box size={13} />,
              selected: other.id === team?.id,
              link: {
                to: "/$slug/projects",
                params: { slug },
                search: { ...arrange, team: other.key, view: timeline ? "timeline" : undefined },
              },
            }),
          ),
        ]}
      />
      <ArrangeBar
        value={arrange}
        onChange={(next) =>
          void navigate({
            to: "/$slug/projects",
            params: { slug },
            search: { ...next, team: teamKey, view: timeline ? "timeline" : undefined },
            replace: true,
          })
        }
      />
      {query.error ? (
        <EmptyState title={t("projects.loadAllFailed")}>{errorMessage(query.error)}</EmptyState>
      ) : query.isPending ? null : timeline ? (
        <Timeline projects={shown} />
      ) : (
        <DataTable
          label={t("projects.title")}
          columns={defined}
          data={shown}
          groups={groups}
          empty={
            <EmptyState title={isFiltered(arrange) ? t("projects.noMatch") : t("projects.empty")} />
          }
        />
      )}
    </>
  );
}
