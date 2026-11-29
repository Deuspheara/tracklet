import { createFileRoute } from "@tanstack/react-router";
import { ArchivePage } from "@/features/archive/archive-page";

export const Route = createFileRoute("/$slug/team/$key_/archive")({
  component: Page,
});

function Page() {
  return <ArchivePage teamKey={Route.useParams().key} />;
}
