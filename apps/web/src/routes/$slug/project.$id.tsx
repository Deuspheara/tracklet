import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { ProjectPage } from "@/features/projects/project-page";

export const Route = createFileRoute("/$slug/project/$id")({
  validateSearch: listSearch,
  component: Project,
});

function Project() {
  return <ProjectPage projectId={Route.useParams().id} />;
}
