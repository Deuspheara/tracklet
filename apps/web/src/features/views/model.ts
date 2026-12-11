/** A saved view: a filter and display options in one stored text, and who sees it. Pure. */

import { type Display, defaultDisplay, displaySchema } from "@/features/issues/display/model";
import { emptyFilter, type Filter, parseFilter } from "@/features/issues/filter/model";
import { t } from "@/i18n";

export type Scope = "workspace" | "team" | "personal";

export const SCOPES: Record<Scope, string> = {
  workspace: t("views.scope.workspace"),
  team: t("views.scope.team"),
  personal: t("views.scope.personal"),
};

export const scopeOf = (view: { shared: boolean; team_id?: string | null }): Scope =>
  !view.shared ? "personal" : view.team_id ? "team" : "workspace";

export const scopeFields = (scope: Scope, teamId: string | null) => ({
  shared: scope !== "personal",
  team_id: scope === "team" ? teamId : null,
});

/** The stored form, which the desktop reads too. */
export const viewJson = (filter: Filter, display: Display) =>
  JSON.stringify({ ...filter, display });

/** What a stored view holds. Views saved before display options existed have none. */
export function readView(json: string): { filter: Filter; display: Display } {
  let raw: unknown = null;
  try {
    raw = JSON.parse(json);
  } catch {
    return { filter: emptyFilter(), display: defaultDisplay() };
  }
  const display = displaySchema.safeParse((raw as { display?: unknown } | null)?.display);
  return {
    filter: parseFilter(raw),
    display: display.success ? display.data : defaultDisplay(),
  };
}
