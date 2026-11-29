/** The issues of one project. */
import { EmptyState } from "@/components/tracklet/empty-state";
import { FilteredIssueList } from "@/features/issues/filtered-list";
import { useWorkspace } from "@/features/workspace/context";
import { ProjectHeader } from "./project-header";

export function ProjectPage({ projectId }: { projectId: string }) {
  const { lookups } = useWorkspace();
  const project = lookups.projects.get(projectId);
  return (
    <>
      <ProjectHeader projectId={projectId} page="issues" />
      {project ? (
        <FilteredIssueList
          key={project.id}
          base={{ project: project.id }}
          empty="This project has no issues"
        />
      ) : (
        <EmptyState title="Project not found" />
      )}
    </>
  );
}
