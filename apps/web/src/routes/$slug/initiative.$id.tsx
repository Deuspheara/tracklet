import { createFileRoute } from "@tanstack/react-router";
import { InitiativePage } from "@/features/initiatives/initiative-page";

export const Route = createFileRoute("/$slug/initiative/$id")({
  component: Initiative,
});

function Initiative() {
  return <InitiativePage initiativeId={Route.useParams().id} />;
}
