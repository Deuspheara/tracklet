/** A project's name, what it is for, its milestones and updates, with its properties beside. */

import { useNavigate } from "@tanstack/react-router";
import { errorMessage } from "@/api/errors";
import { EmptyState } from "@/components/tracklet/empty-state";
import { EditableText } from "@/components/tracklet/form";
import { LinkedDocuments } from "@/features/documents/linked-documents";
import { ProgressChart } from "@/features/insights/progress-chart";
import { Updates } from "@/features/updates/updates";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { Milestones } from "./milestones";
import { ProjectHeader } from "./project-header";
import { ProjectProperties } from "./properties";
import { percent } from "./status";
import { useProject, useProjectChanges } from "./use-project";

export function OverviewPage({ projectId }: { projectId: string }) {
  const { project, isPending, error } = useProject(projectId);
  return (
    <>
      <ProjectHeader projectId={projectId} page="overview" />
      {project ? (
        // Another project is another page: its half-written fields start afresh.
        <Overview key={project.id} projectId={projectId} />
      ) : isPending ? null : (
        <EmptyState title={error ? t("projects.loadFailed") : t("projects.notFound")}>
          {error && errorMessage(error)}
        </EmptyState>
      )}
    </>
  );
}

function Overview({ projectId }: { projectId: string }) {
  const { slug } = useWorkspace();
  const navigate = useNavigate();
  const { project } = useProject(projectId);
  const { change } = useProjectChanges(projectId);
  if (!project) return null;
  const { done, total } = project.progress;

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto lg:flex-row lg:overflow-hidden">
      <div className="min-w-0 flex-1 lg:overflow-y-auto">
        <article className="mx-auto w-full max-w-[808px] px-6 pt-8 pb-16">
          <EditableText
            aria-label={t("projects.projectName")}
            className="h-10 w-full border-transparent bg-transparent px-0 text-heading font-semibold"
            value={project.name}
            onSave={(name) => change({ name })}
          />
          <EditableText
            aria-label={t("projects.summary")}
            placeholder={t("projects.summaryHint")}
            required={false}
            className="w-full border-transparent bg-transparent px-0"
            value={project.summary}
            onSave={(summary) => change({ summary })}
          />
          <p className="mt-3 text-fg-secondary">
            {t("projects.done", { done, total })} · {percent(done, total)}%
          </p>
          <div className="mt-4">
            <ProgressChart about={{ project: projectId }} />
          </div>
          <Milestones projectId={projectId} />
          <Updates about={{ project_id: projectId }} />
          <LinkedDocuments about={{ project_id: projectId, team_id: project.team_ids[0] }} />
        </article>
      </div>
      <aside
        aria-label={t("projects.properties")}
        className="shrink-0 border-t border-subtle lg:w-[260px] lg:overflow-y-auto lg:border-t-0 lg:border-l lg:bg-raised"
      >
        <ProjectProperties
          project={project}
          onArchived={() => void navigate({ to: "/$slug/projects", params: { slug } })}
        />
      </aside>
    </div>
  );
}
