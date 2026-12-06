import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { SplitView } from "@/features/issues/split-view";
import { ViewPage } from "@/features/views/view-page";

export const Route = createFileRoute("/$slug/view/$id")({
  validateSearch: listSearch,
  component: View,
});

function View() {
  return (
    <SplitView>
      <ViewPage viewId={Route.useParams().id} />
    </SplitView>
  );
}
