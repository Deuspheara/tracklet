import { createFileRoute } from "@tanstack/react-router";
import { CyclePage } from "@/features/cycles/cycle-page";
import { listSearch } from "@/features/issues/filters";
import { SplitView } from "@/features/issues/split-view";

export const Route = createFileRoute("/$slug/cycle/$id")({
  validateSearch: listSearch,
  component: Cycle,
});

function Cycle() {
  return (
    <SplitView>
      <CyclePage cycleId={Route.useParams().id} />
    </SplitView>
  );
}
