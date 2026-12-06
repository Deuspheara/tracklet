import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { SplitView } from "@/features/issues/split-view";
import { ProjectPage } from "@/features/projects/project-page";

export const Route = createFileRoute("/$slug/project/$id")({
  validateSearch: listSearch,
  component: Project,
});

function Project() {
  return (
    <SplitView>
      <ProjectPage projectId={Route.useParams().id} />
    </SplitView>
  );
}
