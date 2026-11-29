/** One cycle: what it is for, how far along it is, and its issues. */
import { Link, useNavigate } from "@tanstack/react-router";
import { ArrowRight, MoreHorizontal, PanelRight, Plus } from "lucide-react";
import { useState } from "react";
import type { Cycle } from "@/api/generated";
import { put, remove, useWrite } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { ConfirmButton } from "@/components/tracklet/form";
import { IconButton } from "@/components/tracklet/icon-button";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { useScreenCommands } from "@/features/commands/store";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { FilteredIssueList } from "@/features/issues/filtered-list";
import { useUpdateIssue } from "@/features/issues/mutations";
import { IssueSearchDialog } from "@/features/issues/pickers/issue-search";
import { ViewToggle } from "@/features/issues/view-toggle";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { formatDay, today } from "@/lib/dates";
import { capacityText } from "./capacity";
import { CycleDialog } from "./cycle-dialog";
import { CyclePanel } from "./cycle-panel";
import { cycleStatus } from "./dates";
import { useCycles } from "./queries";
import { useCycleActions } from "./use-cycle-actions";

export function CyclePage({ cycleId }: { cycleId: string }) {
  const { lookups } = useWorkspace();
  const known = lookups.cycles.get(cycleId);
  if (!known) return <Missing />;
  return <Found teamId={known.team_id} cycleId={cycleId} />;
}

function Missing() {
  return (
    <>
      <PageHeader crumbs={["Cycle"]} />
      <EmptyState title="Cycle not found">It may have been archived or deleted.</EmptyState>
    </>
  );
}

function Found(props: { teamId: string; cycleId: string }) {
  const query = useCycles(props.teamId);
  const cycle = query.data?.find((c) => c.id === props.cycleId);
  if (!cycle) return query.isPending ? null : <Missing />;
  return <Shown key={cycle.id} cycle={cycle} cycles={query.data ?? []} />;
}

const STATUS = { current: "Current", upcoming: "Upcoming", past: "Done" };

function Shown({ cycle, cycles }: { cycle: Cycle; cycles: Cycle[] }) {
  const { slug, lookups } = useWorkspace();
  const team = lookups.teams.get(cycle.team_id);
  const navigate = useNavigate();
  const { write } = useWrite();
  const updateIssue = useUpdateIssue();
  const [dialog, setDialog] = useState<"edit" | "add" | null>(null);
  // Open beside the list where there is room for both.
  const [panel, setPanel] = useState(() => window.matchMedia("(min-width: 1024px)").matches);
  const { done, total } = cycle.progress;
  const now = today();
  const capacity = capacityText(cycles, cycle, now);
  const actions = useCycleActions(cycle);
  useScreenCommands(
    done < total
      ? [
          {
            id: "roll-over",
            label: "Roll over unfinished cycle issues",
            icon: ArrowRight,
            run: actions.rollOver,
          },
        ]
      : [],
  );
  const leave = () =>
    void navigate({
      to: "/$slug/team/$key/cycles",
      params: { slug, key: team?.key ?? "" },
    });

  return (
    <>
      <PageHeader
        crumbs={[
          <Link key="cycles" to="/$slug/team/$key/cycles" params={{ slug, key: team?.key ?? "" }}>
            Cycles
          </Link>,
          <span key="cycle" className="flex items-center gap-2">
            {team?.name} · {cycle.name}
            <span className="text-xs font-normal text-fg-tertiary max-md:hidden">
              {formatDay(cycle.starts_on)} – {formatDay(cycle.ends_on)}
            </span>
            <span className="rounded-full bg-control px-2 py-0.5 text-xs font-medium text-fg-secondary">
              {STATUS[cycleStatus(cycle, now)]}
            </span>
          </span>,
        ]}
        actions={
          <>
            <SiblingKeys kind="cycle" id={cycle.id} />
            <FavoriteButton kind="cycle" id={cycle.id} label={cycle.name} />
            <ViewToggle teamId={cycle.team_id} />
            {done < total && (
              <Button size="sm" variant="outline" onClick={actions.rollOver}>
                <ArrowRight /> Roll over
              </Button>
            )}
            {cycleStatus(cycle, now) === "upcoming" && (
              <Button size="sm" variant="outline" onClick={actions.start}>
                Start now
              </Button>
            )}
            <IconButton label="Add issues" onClick={() => setDialog("add")}>
              <Plus size={15} />
            </IconButton>
            <ConfirmButton
              title="Delete this cycle?"
              description="Its issues stay, without a cycle. This cannot be undone."
              confirm="Delete"
              onConfirm={() => void write(remove("cycle", cycle.id)).then(leave)}
              trigger={(confirm) => (
                <DropdownMenu>
                  <DropdownMenuTrigger
                    aria-label="Cycle actions"
                    className="flex size-7 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover hover:text-fg"
                  >
                    <MoreHorizontal size={16} />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-44">
                    <DropdownMenuItem onClick={() => setDialog("edit")}>
                      Edit cycle
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      onClick={() =>
                        void write(
                          put("cycle_archive", { cycle_id: cycle.id, archived_at: Date.now() }),
                        ).then(leave)
                      }
                    >
                      Archive cycle
                    </DropdownMenuItem>
                    <DropdownMenuItem variant="destructive" onClick={confirm}>
                      Delete cycle
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            />
            <IconButton
              label="Cycle progress"
              aria-pressed={panel}
              className="aria-pressed:bg-control-active"
              onClick={() => setPanel(!panel)}
            >
              <PanelRight size={15} />
            </IconButton>
          </>
        }
      />
      <div className="relative flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
          <FilteredIssueList
            teamId={cycle.team_id}
            base={{ team: cycle.team_id, cycle: cycle.id }}
            empty="No issues in this cycle yet"
          />
        </div>
        {panel && <CyclePanel cycle={cycle} capacity={capacity} />}
      </div>
      {dialog === "edit" && (
        <CycleDialog teamId={cycle.team_id} cycle={cycle} onClose={() => setDialog(null)} />
      )}
      {dialog === "add" && (
        <IssueSearchDialog
          title="Add to the cycle"
          teamId={cycle.team_id}
          exclude={[]}
          onPick={(issue) => updateIssue(issue.id, { cycle_id: cycle.id })}
          onClose={() => setDialog(null)}
        />
      )}
    </>
  );
}
