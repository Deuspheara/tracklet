/** "Save view" beside a list's filter: keeps what is shown under a name. */

import { useNavigate, useSearch } from "@tanstack/react-router";
import { insert, useWrite } from "@/api/records";
import { useListDisplay } from "@/features/issues/display/use-display";
import { emptyFilter, isEmpty, parseFilter } from "@/features/issues/filter/model";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { scopeFields, viewJson } from "./model";
import { ViewDialog, type ViewNaming } from "./view-dialog";

export function SaveView({
  teamId,
  open,
  onOpenChange,
}: {
  teamId?: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const { slug } = useWorkspace();
  const search = useSearch({ strict: false }) as { filter?: unknown };
  const { display } = useListDisplay(teamId);
  const { write } = useWrite();
  const navigate = useNavigate();
  const filter = search.filter === undefined ? emptyFilter() : parseFilter(search.filter);
  if (isEmpty(filter)) return null;

  const save = async ({ name, scope, teamId }: ViewNaming) => {
    const id = crypto.randomUUID();
    await write(
      insert(
        "view",
        { name, filter: viewJson(filter, display), ...scopeFields(scope, teamId) },
        id,
      ),
    );
    void navigate({ to: "/$slug/view/$id", params: { slug, id }, search: {} });
  };

  return (
    <>
      <button
        type="button"
        onClick={() => onOpenChange(true)}
        className="flex h-6 items-center rounded-full border border-strong px-2 text-xs font-medium text-fg-secondary hover:bg-popover-hover"
      >
        {t("views.save")}
      </button>
      {open && (
        <ViewDialog
          title={t("views.new")}
          initial={{ name: "", scope: teamId ? "team" : "personal", teamId: teamId ?? null }}
          onSave={save}
          onClose={() => onOpenChange(false)}
        />
      )}
    </>
  );
}
