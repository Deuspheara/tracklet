import { Link } from "@tanstack/react-router";
import { Archive, CircleDashed, Contrast, Copy } from "lucide-react";
import { EmptyState } from "@/components/tracklet/empty-state";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { FilteredIssueList } from "./filtered-list";

export type TeamScope = "all" | "active" | "backlog";

const TABS = [
  { scope: "all", label: t("team.all"), icon: <Copy size={13} /> },
  { scope: "active", label: t("team.active"), icon: <Contrast size={13} /> },
  { scope: "backlog", label: t("status.backlog"), icon: <CircleDashed size={13} /> },
] as const;

export function TeamPage({ teamKey, scope }: { teamKey: string; scope: TeamScope }) {
  const { slug, lookups } = useWorkspace();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title={t("team.notFound")} />
      </>
    );
  }
  return (
    <>
      <PageHeader
        title={t("team.title", { team: team.name })}
        crumbs={[team.name, t("projects.issues")]}
        actions={
          <Link
            to="/$slug/team/$key/archive"
            params={{ slug, key: team.key }}
            aria-label={t("team.archive")}
            title={t("team.archive")}
            className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
          >
            <Archive size={15} />
          </Link>
        }
      />
      <FilteredIssueList
        key={`${team.id}:${scope}`}
        teamId={team.id}
        base={{ team: team.id, scope }}
        tabs={TABS.map((item) => ({
          label: item.label,
          icon: item.icon,
          selected: item.scope === scope,
          link: {
            to: "/$slug/team/$key",
            params: { slug, key: team.key },
            search: { scope: item.scope },
          },
        }))}
        savable
        empty={t("team.empty")}
      />
    </>
  );
}
