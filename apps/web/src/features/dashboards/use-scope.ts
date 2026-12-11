/** Which issues a tile counts, as names to choose from and as a query. */

import { useRecords } from "@/api/records";
import { isEmpty } from "@/features/issues/filter/model";
import type { IssueFilters } from "@/features/issues/queries";
import { readView } from "@/features/views/model";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { today } from "@/lib/dates";
import type { Scope } from "./tiles";

export function useScopes() {
  const { directory } = useWorkspace();
  const views = useRecords("view");
  const choices = {
    team: directory.teams,
    project: directory.projects,
    view: [...(views.data ?? [])].sort((a, b) => a.name.localeCompare(b.name)),
  };

  const name = (scope: Scope) => {
    if (scope === "all") return t("dashboards.allIssues");
    const [of, id] = Object.entries(scope)[0] as [keyof typeof choices, string];
    return choices[of].find((c) => c.id === id)?.name ?? t("dashboards.removed");
  };

  /** `null` for a view that is gone: its tile counts nothing. */
  const query = (scope: Scope): IssueFilters | null => {
    const base = { today: today() };
    if (scope === "all") return base;
    if ("team" in scope) return { ...base, team: scope.team };
    if ("project" in scope) return { ...base, project: scope.project };
    const view = choices.view.find((v) => v.id === scope.view);
    if (!view) return null;
    const { filter } = readView(view.filter);
    return {
      ...base,
      team: view.team_id ?? undefined,
      filter: isEmpty(filter) ? undefined : JSON.stringify(filter),
    };
  };

  return { choices, name, query, loading: views.isPending };
}
