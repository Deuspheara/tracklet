import { createFileRoute } from "@tanstack/react-router";
import { CyclesPage } from "@/features/cycles/cycles-page";

export const Route = createFileRoute("/$slug/team/$key_/cycles")({
  component: Cycles,
});

function Cycles() {
  return <CyclesPage teamKey={Route.useParams().key} />;
}
