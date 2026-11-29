import { Link } from "@tanstack/react-router";
import { Archive, CircleDashed, Contrast, Copy } from "lucide-react";
import { EmptyState } from "@/components/tracklet/empty-state";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { FilteredIssueList } from "./filtered-list";
import { TabBar } from "./tab-bar";
import { ViewToggle } from "./view-toggle";

export type TeamScope = "all" | "active" | "backlog";

const TABS = [
  { scope: "all", label: "All issues", icon: <Copy size={13} /> },
  { scope: "active", label: "Active", icon: <Contrast size={13} /> },
  { scope: "backlog", label: "Backlog", icon: <CircleDashed size={13} /> },
] as const;

export function TeamPage({ teamKey, scope }: { teamKey: string; scope: TeamScope }) {
  const { slug, lookups } = useWorkspace();
  const team = lookups.teamsByKey.get(teamKey.toUpperCase());
  if (!team) {
    return (
      <>
        <PageHeader crumbs={[teamKey]} />
        <EmptyState title="Team not found" />
      </>
    );
  }
  return (
    <>
      <PageHeader
        crumbs={[team.name, "Issues"]}
        actions={
          <>
            <Link
              to="/$slug/team/$key/archive"
              params={{ slug, key: team.key }}
              aria-label="Archive"
              title="Archive"
              className="flex size-7 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover hover:text-fg"
            >
              <Archive size={15} />
            </Link>
            <ViewToggle teamId={team.id} />
          </>
        }
      />
      <TabBar
        tabs={TABS.map((t) => ({
          label: t.label,
          icon: t.icon,
          selected: t.scope === scope,
          link: {
            to: "/$slug/team/$key",
            params: { slug, key: team.key },
            search: { scope: t.scope },
          },
        }))}
      />
      <FilteredIssueList
        key={`${team.id}:${scope}`}
        teamId={team.id}
        base={{ team: team.id, scope }}
        savable
        empty="No issues here"
      />
    </>
  );
}
