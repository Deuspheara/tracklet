/** The issues of one project. */
import { EmptyState } from "@/components/tracklet/empty-state";
import { FilteredIssueList } from "@/features/issues/filtered-list";
import { useWorkspace } from "@/features/workspace/context";
import { ProjectHeader, useProjectTabs } from "./project-header";

export function ProjectPage({ projectId }: { projectId: string }) {
  const { lookups } = useWorkspace();
  const project = lookups.projects.get(projectId);
  const tabs = useProjectTabs(projectId, "issues");
  return (
    <>
      <ProjectHeader projectId={projectId} page="issues" />
      {project ? (
        <FilteredIssueList
          key={project.id}
          tabs={tabs}
          base={{ project: project.id }}
          empty="This project has no issues"
        />
      ) : (
        <EmptyState title="Project not found" />
      )}
    </>
  );
}
