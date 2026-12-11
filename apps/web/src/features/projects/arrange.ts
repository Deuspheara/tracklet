/** Which projects the list shows, in which order and under which headings. Pure. */

import { z } from "zod";
import type { Project } from "@/api/generated";
import { t } from "@/i18n";
import { PRIORITIES } from "@/lib/priority";
import { type Dependency, violated } from "./dependencies";
import { PROJECT_STATUS, PROJECT_STATUSES } from "./status";

export const GROUPS = {
  status: t("field.status"),
  priority: t("field.priority"),
  label: t("field.label"),
} as const;
export const ORDERS = {
  priority: t("field.priority"),
  target: t("projects.targetDate"),
} as const;
export const DEPENDENCIES = {
  blocked: t("projects.blocked"),
  blocking: t("projects.blocking"),
  broken: t("projects.broken"),
} as const;
type DependencyKind = keyof typeof DEPENDENCIES;

const list = z.array(z.string()).optional().catch(undefined);

/** What the address of the list says about it. */
export const arrangement = z.object({
  /** By status when absent, as on the desktop. */
  group: z.enum(["status", "priority", "label", "none"]).optional().catch(undefined),
  order: z.enum(["priority", "target"]).optional().catch(undefined),
  status: list,
  priority: list,
  label: list,
  dependency: list,
});
export type Arrangement = z.infer<typeof arrangement>;

export const isFiltered = (a: Arrangement) =>
  !!(a.status?.length || a.priority?.length || a.label?.length || a.dependency?.length);

function matches(
  kind: string,
  project: Project,
  all: Dependency[],
  byId: Map<string, Project>,
): boolean {
  const waits = all.filter((d) => d.project_id === project.id);
  switch (kind as DependencyKind) {
    case "blocked":
      return waits.length > 0;
    case "blocking":
      return all.some((d) => d.blocker_id === project.id);
    case "broken":
      return waits.some((d) => {
        const blocker = byId.get(d.blocker_id);
        return !!blocker && violated(blocker, project);
      });
    default:
      return false;
  }
}

/** Urgent first, then high to low, then those without. */
const rank = (priority: number) => priority || 5;

/**
 * The projects that pass every filter (any of the values chosen for one passes it), ordered.
 * `projects` come by name, which stays the order among equals.
 */
export function arranged(projects: Project[], a: Arrangement, all: Dependency[]): Project[] {
  const byId = new Map(projects.map((p) => [p.id, p]));
  const any = (chosen: string[] | undefined, test: (value: string) => boolean) =>
    !chosen?.length || chosen.some(test);
  const shown = projects.filter(
    (p) =>
      any(a.status, (s) => p.status === s) &&
      any(a.priority, (n) => p.priority === Number(n)) &&
      any(a.label, (l) => p.label_ids.includes(l)) &&
      any(a.dependency, (kind) => matches(kind, p, all, byId)),
  );
  if (a.order === "priority") shown.sort((x, y) => rank(x.priority) - rank(y.priority));
  if (a.order === "target") {
    const end = (p: Project) => p.target_on ?? Number.MAX_SAFE_INTEGER;
    shown.sort((x, y) => end(x) - end(y));
  }
  return shown;
}

export interface Group {
  key: string;
  title: string;
}

/** The headings of a grouping and which of them a project is under: several, with labels. */
export function grouping(
  by: keyof typeof GROUPS,
  labels: { id: string; name: string }[],
): { headings: Group[]; of: (project: Project) => string[] } {
  if (by === "status") {
    return {
      headings: PROJECT_STATUSES.map((s) => ({ key: s, title: PROJECT_STATUS[s].label })),
      of: (p) => [p.status],
    };
  }
  if (by === "priority") {
    return {
      headings: [1, 2, 3, 4, 0].map((n) => ({ key: String(n), title: PRIORITIES[n] ?? "" })),
      of: (p) => [String(p.priority)],
    };
  }
  const known = new Set(labels.map((l) => l.id));
  return {
    headings: [
      ...labels.map((l) => ({ key: l.id, title: l.name })),
      { key: "none", title: t("projects.noLabel") },
    ],
    of: (p) => {
      const carried = p.label_ids.filter((id) => known.has(id));
      return carried.length ? carried : ["none"];
    },
  };
}
