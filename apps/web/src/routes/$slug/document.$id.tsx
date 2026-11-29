import { createFileRoute } from "@tanstack/react-router";
import { DocumentPage } from "@/features/documents/document-page";

export const Route = createFileRoute("/$slug/document/$id")({
  component: Document,
});

function Document() {
  return <DocumentPage documentId={Route.useParams().id} />;
}
