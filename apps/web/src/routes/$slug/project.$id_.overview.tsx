import { createFileRoute } from "@tanstack/react-router";
import { OverviewPage } from "@/features/projects/overview-page";

export const Route = createFileRoute("/$slug/project/$id_/overview")({
  component: Overview,
});

function Overview() {
  return <OverviewPage projectId={Route.useParams().id} />;
}
