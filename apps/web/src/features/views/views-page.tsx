/** Every saved view you can see, by who sees it. */

import { Link } from "@tanstack/react-router";
import { LayoutGrid, List } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { useRecords } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { userName } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { readView, SCOPES, type Scope, scopeOf } from "./model";

const ORDER: Scope[] = ["workspace", "team", "personal"];

export function ViewsPage({ teamKey }: { teamKey?: string }) {
  const { slug, lookups } = useWorkspace();
  const team = teamKey ? lookups.teamsByKey.get(teamKey.toUpperCase()) : undefined;
  const views = useRecords("view");
  const found = (views.data ?? []).filter((v) => !team || v.team_id === team.id);
  const sorted = [...found].sort((a, b) => a.name.localeCompare(b.name));
  return (
    <>
      <PageHeader
        title={team ? t("views.teamTitle", { team: team.name }) : t("nav.views")}
        crumbs={team ? [team.name, t("nav.views")] : [t("nav.views")]}
      />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {views.error && (
          <EmptyState title={t("views.loadFailed")}>{errorMessage(views.error)}</EmptyState>
        )}
        {views.data && sorted.length === 0 && (
          <EmptyState title={t("views.empty")}>{t("views.emptyNote")}</EmptyState>
        )}
        {ORDER.map((scope) => {
          const found = sorted.filter((v) => scopeOf(v) === scope);
          if (found.length === 0) return null;
          return (
            <section key={scope} aria-label={SCOPES[scope]}>
              <h2 className="flex h-9 items-center bg-group-header px-6 font-medium text-fg-secondary">
                {SCOPES[scope]}
              </h2>
              <ul>
                {found.map((view) => (
                  <li
                    key={view.id}
                    className="flex h-11 items-center border-b border-subtle pr-4 hover:bg-row-hover"
                  >
                    <Link
                      to="/$slug/view/$id"
                      params={{ slug, id: view.id }}
                      className="flex h-full min-w-0 flex-1 items-center gap-3 pl-6"
                    >
                      <span className="text-fg-tertiary" aria-hidden>
                        {readView(view.filter).display.board ? (
                          <LayoutGrid size={15} />
                        ) : (
                          <List size={15} />
                        )}
                      </span>
                      <span className="truncate font-medium text-fg">{view.name}</span>
                      <span className="ml-auto shrink-0 text-xs text-fg-tertiary">
                        {view.team_id && `${lookups.teams.get(view.team_id)?.name} · `}
                        {userName(lookups, view.owner_id)}
                      </span>
                    </Link>
                    <span className="ml-3">
                      <FavoriteButton kind="view" id={view.id} label={view.name} />
                    </span>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
      </div>
    </>
  );
}
