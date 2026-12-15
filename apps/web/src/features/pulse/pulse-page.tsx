/** What was last said about every project and initiative, newest first. */

import { Link } from "@tanstack/react-router";
import { Activity, Target } from "lucide-react";
import { errorMessage } from "@/api/errors";
import { useRecords } from "@/api/records";
import { EmptyState } from "@/components/tracklet/empty-state";
import { ProjectIcon } from "@/features/avatars/icons";
import { PageHeader } from "@/features/shell/page-header";
import { UpdateCard } from "@/features/updates/update-card";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function PulsePage() {
  const { slug, lookups } = useWorkspace();
  const projects = useRecords("project_update");
  const initiatives = useRecords("initiative_update");
  const names = useRecords("initiative");
  const items = [
    ...(projects.data ?? []).flatMap((update) => {
      const about = lookups.projects.get(update.project_id);
      return about ? [{ update, about, kind: "project" as const }] : [];
    }),
    ...(initiatives.data ?? []).flatMap((update) => {
      const about = names.data?.find(
        (i) => i.id === update.initiative_id && i.archived_at === null,
      );
      return about ? [{ update, about, kind: "initiative" as const }] : [];
    }),
  ].sort((a, b) => b.update.created_at - a.update.created_at);
  const loading = projects.isPending || initiatives.isPending;
  const error = projects.error ?? initiatives.error;

  return (
    <>
      <PageHeader crumbs={[t("nav.pulse")]} />
      <div className="min-h-0 flex-1 overflow-y-auto">
        {error && <EmptyState title={t("pulse.loadFailed")}>{errorMessage(error)}</EmptyState>}
        {!loading && !error && items.length === 0 && (
          <EmptyState title={t("pulse.empty")} icon={<Activity size={32} strokeWidth={1.25} />}>
            {t("pulse.emptyHint")}
          </EmptyState>
        )}
        <ol
          aria-label={t("pulse.updates")}
          className="mx-auto flex max-w-[720px] flex-col gap-3 px-6 py-6"
        >
          {items.map(({ update, about, kind }) => (
            <li key={update.id}>
              <UpdateCard
                update={update}
                subject={
                  <Link
                    to={
                      kind === "project" ? "/$slug/project/$id/overview" : "/$slug/initiative/$id"
                    }
                    params={{ slug, id: about.id }}
                    className="flex items-center gap-2 font-medium text-fg"
                  >
                    {kind === "project" ? (
                      <ProjectIcon project={about} size={15} />
                    ) : (
                      <Target size={15} style={{ color: about.color }} />
                    )}
                    {about.name}
                  </Link>
                }
              />
            </li>
          ))}
        </ol>
      </div>
    </>
  );
}
