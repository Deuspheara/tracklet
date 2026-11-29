/** One dashboard: its name and its charts, kept together for the whole workspace. */
import { Link, useNavigate } from "@tanstack/react-router";
import { Plus, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { errorMessage } from "@/api/errors";
import { remove, update, useRecords, useWrite } from "@/api/records";
import type { DashboardRecord } from "@/api/records.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { ConfirmButton, EditableText } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { Button } from "@/components/ui/button";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { TileCard } from "./tile-card";
import {
  MAX_BYTES,
  NEW_TILE,
  readableTiles,
  replaced,
  storedTiles,
  swapped,
  without,
} from "./tiles";

export function DashboardPage({ id }: { id: string }) {
  const dashboards = useRecords("dashboard");
  const found = dashboards.data?.find((d) => d.id === id);
  if (found) return <Shown dashboard={found} />;
  return (
    <>
      <PageHeader crumbs={["Dashboard"]} />
      {!dashboards.isPending && (
        <EmptyState
          title={dashboards.error ? "The dashboard could not be loaded" : "Dashboard not found"}
        >
          {dashboards.error ? errorMessage(dashboards.error) : "It may have been deleted."}
        </EmptyState>
      )}
    </>
  );
}

function Shown({ dashboard }: { dashboard: DashboardRecord }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const { send, write, isPending } = useWrite();
  const stored = storedTiles(dashboard.tiles);
  const tiles = readableTiles(stored);
  const keep = (next: unknown[]) => {
    const text = JSON.stringify(next);
    if (new Blob([text]).size > MAX_BYTES) {
      toast.error("This dashboard cannot hold more charts");
      return;
    }
    send(update("dashboard", dashboard.id, { tiles: text }));
  };

  return (
    <>
      <PageHeader
        crumbs={[
          <Link key="all" to="/$slug/dashboards" params={{ slug }}>
            Dashboards
          </Link>,
          dashboard.name,
        ]}
        actions={
          <>
            <Button
              size="sm"
              variant="outline"
              disabled={isPending}
              onClick={() => keep([...stored, NEW_TILE])}
            >
              <Plus /> Add chart
            </Button>
            <ConfirmButton
              title="Delete this dashboard?"
              description="Everyone loses it. The issues it counts stay as they are."
              confirm="Delete"
              onConfirm={() =>
                void write(remove("dashboard", dashboard.id)).then(() =>
                  navigate({ to: "/$slug/dashboards", params: { slug } }),
                )
              }
              trigger={(open) => (
                <IconButton label="Delete dashboard" onClick={open}>
                  <Trash2 size={15} />
                </IconButton>
              )}
            />
          </>
        }
      />
      <div className="min-h-0 flex-1 overflow-y-auto p-4 md:p-6">
        <EditableText
          aria-label="Dashboard name"
          maxLength={80}
          className="mb-4 h-9 w-full max-w-md border-transparent px-1 text-title font-semibold"
          value={dashboard.name}
          onSave={(name) => send(update("dashboard", dashboard.id, { name }))}
        />
        {tiles.length === 0 && <EmptyState title="No charts">Add one above.</EmptyState>}
        <div className="grid gap-4 xl:grid-cols-2">
          {tiles.map(({ at, tile }, i) => {
            const before = tiles[i - 1]?.at;
            const after = tiles[i + 1]?.at;
            return (
              <TileCard
                key={at}
                tile={tile}
                busy={isPending}
                onChange={(next) => keep(replaced(stored, at, next))}
                onMove={{
                  earlier:
                    before === undefined ? undefined : () => keep(swapped(stored, at, before)),
                  later: after === undefined ? undefined : () => keep(swapped(stored, at, after)),
                }}
                onRemove={() => keep(without(stored, at))}
              />
            );
          })}
        </div>
      </div>
    </>
  );
}
