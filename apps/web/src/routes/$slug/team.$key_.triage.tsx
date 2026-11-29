import { createFileRoute } from "@tanstack/react-router";
import { TriagePage } from "@/features/triage/triage-page";

export const Route = createFileRoute("/$slug/team/$key_/triage")({
  component: Page,
});

function Page() {
  return <TriagePage teamKey={Route.useParams().key} />;
}
