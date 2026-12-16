/** One saved view: its issues, as saved until the filter or display is changed. */

import { Link, useNavigate, useSearch } from "@tanstack/react-router";
import { MoreHorizontal } from "lucide-react";
import { useMemo, useState } from "react";
import { insert, remove, update, useRecords, useWrite } from "@/api/records";
import type { ViewRecord } from "@/api/records.gen";
import { EmptyState } from "@/components/tracklet/empty-state";
import { ConfirmButton } from "@/components/tracklet/form";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { SavedDisplay, useListDisplay } from "@/features/issues/display/use-display";
import { type Filter, parseFilter } from "@/features/issues/filter/model";
import { FilteredIssueList } from "@/features/issues/filtered-list";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { readView, scopeFields, scopeOf, viewJson } from "./model";
import { ViewDialog } from "./view-dialog";

export function ViewPage({ viewId }: { viewId: string }) {
  const views = useRecords("view");
  const view = views.data?.find((v) => v.id === viewId);
  if (view) return <Saved key={view.id} view={view} />;
  return (
    <>
      <PageHeader crumbs={[t("views.view")]} />
      {!views.isPending && <EmptyState title={t("views.notFound")}>{t("views.gone")}</EmptyState>}
    </>
  );
}

function Saved({ view }: { view: ViewRecord }) {
  const stored = useMemo(() => readView(view.filter), [view.filter]);
  return (
    <SavedDisplay value={stored.display}>
      <Shown view={view} saved={stored.filter} />
    </SavedDisplay>
  );
}

function Shown({ view, saved }: { view: ViewRecord; saved: Filter }) {
  const { slug, me, directory } = useWorkspace();
  const navigate = useNavigate();
  const search = useSearch({ strict: false }) as { filter?: unknown; display?: unknown };
  const teamId = view.team_id ?? undefined;
  const { display } = useListDisplay(teamId);
  const { send, write } = useWrite();
  const [renaming, setRenaming] = useState(false);
  // Others' personal views are not sent; shared ones are changed by their owner or an admin.
  const mine = view.owner_id === me || directory.me.role >= 2;
  const changed = search.filter !== undefined || search.display !== undefined;
  const filter = search.filter === undefined ? saved : parseFilter(search.filter);
  const clear = () =>
    void navigate({ to: "/$slug/view/$id", params: { slug, id: view.id }, replace: true });
  const leave = () => void navigate({ to: "/$slug/views", params: { slug } });

  return (
    <>
      <PageHeader
        crumbs={[
          <Link key="all" to="/$slug/views" params={{ slug }}>
            {t("nav.views")}
          </Link>,
          view.name,
        ]}
        actions={
          <>
            <SiblingKeys kind="view" id={view.id} />
            <FavoriteButton kind="view" id={view.id} label={view.name} />
            <ConfirmButton
              title={t("views.deleteTitle")}
              description={t("views.deleteNote")}
              confirm={t("common.delete")}
              onConfirm={() => void write(remove("view", view.id)).then(leave)}
              trigger={(confirm) => (
                <DropdownMenu>
                  <DropdownMenuTrigger
                    aria-label={t("views.actions")}
                    className="ui-button flex size-7 items-center justify-center rounded-full text-fg-tertiary hover:bg-popover-hover hover:text-fg"
                  >
                    <MoreHorizontal size={16} />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-44">
                    {mine && (
                      <DropdownMenuItem onClick={() => setRenaming(true)}>
                        {t("views.renameOrShareMenu")}
                      </DropdownMenuItem>
                    )}
                    <DropdownMenuItem
                      onClick={() => {
                        const id = crypto.randomUUID();
                        const copy = {
                          name: `Copy of ${view.name}`,
                          filter: viewJson(filter, display),
                          ...scopeFields("personal", null),
                        };
                        void write(insert("view", copy, id)).then(() =>
                          navigate({ to: "/$slug/view/$id", params: { slug, id } }),
                        );
                      }}
                    >
                      {t("views.duplicate")}
                    </DropdownMenuItem>
                    {mine && (
                      <DropdownMenuItem variant="destructive" onClick={confirm}>
                        {t("views.delete")}
                      </DropdownMenuItem>
                    )}
                  </DropdownMenuContent>
                </DropdownMenu>
              )}
            />
          </>
        }
      />
      <FilteredIssueList
        teamId={teamId}
        // A team's view lists that team's issues, whatever its conditions say.
        base={teamId ? { team: teamId } : {}}
        saved={saved}
        empty={t("views.noMatch")}
        actions={
          changed && (
            <>
              {mine && (
                <Button
                  size="xs"
                  onClick={() =>
                    void write(update("view", view.id, { filter: viewJson(filter, display) })).then(
                      clear,
                    )
                  }
                >
                  {t("views.saveChanges")}
                </Button>
              )}
              <Button size="xs" variant="ghost" onClick={clear}>
                {t("views.discard")}
              </Button>
            </>
          )
        }
      />
      {renaming && (
        <ViewDialog
          title={t("views.renameOrShare")}
          initial={{ name: view.name, scope: scopeOf(view), teamId: view.team_id }}
          onSave={async ({ name, scope, teamId }) =>
            send(update("view", view.id, { name, ...scopeFields(scope, teamId) }))
          }
          onClose={() => setRenaming(false)}
        />
      )}
    </>
  );
}
