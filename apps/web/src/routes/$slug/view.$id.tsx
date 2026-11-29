import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { ViewPage } from "@/features/views/view-page";

export const Route = createFileRoute("/$slug/view/$id")({
  validateSearch: listSearch,
  component: View,
});

function View() {
  return <ViewPage viewId={Route.useParams().id} />;
}
