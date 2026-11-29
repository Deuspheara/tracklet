import { useQuery } from "@tanstack/react-query";
import { listProjectsOptions } from "@/api/generated/@tanstack/react-query.gen";
import { useRecords } from "@/api/records";
import type { InitiativeRecord } from "@/api/records.gen";
import { useWorkspace } from "@/features/workspace/context";
import { family, rollUp } from "./model";

export interface Initiative extends InitiativeRecord {
  parent: string | null;
  /** 0 none, 1 urgent to 4 low. */
  priority: number;
  labelIds: string[];
  /** The health its latest update gave, if it has one. */
  health: number | null;
  projectIds: string[];
  /** The issues of its projects and of those of every initiative under it. */
  progress: { total: number; done: number };
}

/** The initiatives not archived, by name. */
export function useInitiatives() {
  const { id: ws } = useWorkspace();
  const rows = useRecords("initiative");
  const plans = useRecords("initiative_plan");
  const members = useRecords("initiative_project");
  const updates = useRecords("initiative_update");
  const projects = useQuery(listProjectsOptions({ path: { ws } }));
  const live = (rows.data ?? []).filter((i) => i.archived_at === null);
  const parentOf = (id: string) => {
    const parent = plans.data?.find((p) => p.initiative_id === id)?.parent_id ?? null;
    // Under an archived initiative is under none.
    return live.some((i) => i.id === parent) ? parent : null;
  };
  const nodes = live.map((i) => ({ id: i.id, parent: parentOf(i.id) }));
  const initiatives: Initiative[] = live
    .map((i) => {
      const under = new Set(family(nodes, i.id));
      const counted = new Set(
        members.data?.filter((m) => under.has(m.initiative_id)).map((m) => m.project_id),
      );
      return {
        ...i,
        parent: parentOf(i.id),
        priority: plans.data?.find((p) => p.initiative_id === i.id)?.priority ?? 0,
        labelIds: plans.data?.find((p) => p.initiative_id === i.id)?.label_ids ?? [],
        health:
          updates.data
            ?.filter((u) => u.initiative_id === i.id)
            .sort((a, b) => b.created_at - a.created_at)[0]?.health ?? null,
        projectIds:
          members.data?.filter((m) => m.initiative_id === i.id).map((m) => m.project_id) ?? [],
        progress: rollUp(
          (projects.data ?? []).filter((p) => counted.has(p.id)).map((p) => p.progress),
        ),
      };
    })
    .sort((a, b) => a.name.localeCompare(b.name));
  return {
    initiatives,
    projects: projects.data ?? [],
    isPending: rows.isPending,
    error: rows.error,
  };
}
