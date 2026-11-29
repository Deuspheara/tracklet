/** Every dashboard of the workspace. */
import { Link, useNavigate } from "@tanstack/react-router";
import { LayoutDashboard, Plus } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { insert, useRecords, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { Button } from "@/components/ui/button";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { DEFAULT_TILES, readableTiles, storedTiles } from "./tiles";

export function DashboardsPage() {
  const { slug, lookups, me } = useWorkspace();
  const navigate = useNavigate();
  const dashboards = useRecords("dashboard");
  const { write, isPending } = useWrite();
  const sorted = [...(dashboards.data ?? [])].sort((a, b) => a.name.localeCompare(b.name));
  const create = () =>
    void write(
      insert("dashboard", {
        name: "New dashboard",
        tiles: JSON.stringify(DEFAULT_TILES),
        creator_id: me,
        created_at: Date.now(),
      }),
    ).then(([id = ""]) => navigate({ to: "/$slug/dashboard/$id", params: { slug, id } }));

  return (
    <>
      <PageHeader
        crumbs={["Dashboards"]}
        actions={
          <Button size="sm" variant="outline" disabled={isPending} onClick={create}>
            <Plus /> New dashboard
          </Button>
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {dashboards.error && (
          <EmptyState title="The dashboards could not be loaded">
            {errorMessage(dashboards.error)}
          </EmptyState>
        )}
        {dashboards.data?.length === 0 && (
          <EmptyState title="No dashboards">
            A dashboard keeps several charts together, for the whole workspace.
          </EmptyState>
        )}
        <ul>
          {sorted.map((dashboard) => {
            const charts = readableTiles(storedTiles(dashboard.tiles)).length;
            return (
              <li key={dashboard.id} className="h-11 border-b border-subtle hover:bg-row-hover">
                <Link
                  to="/$slug/dashboard/$id"
                  params={{ slug, id: dashboard.id }}
                  className="flex h-full items-center gap-3 px-6"
                >
                  <LayoutDashboard size={15} className="text-fg-tertiary" aria-hidden />
                  <span className="truncate font-medium text-fg">{dashboard.name}</span>
                  <span className="ml-auto shrink-0 text-xs text-fg-tertiary">
                    {charts} {charts === 1 ? "chart" : "charts"} ·{" "}
                    {userName(lookups, dashboard.creator_id)}
                  </span>
                </Link>
              </li>
            );
          })}
        </ul>
      </div>
    </>
  );
}
