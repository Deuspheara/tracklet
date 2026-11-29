import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { DocumentsPage } from "@/features/documents/documents-page";

export const Route = createFileRoute("/$slug/documents")({
  validateSearch: z.object({ team: z.string().optional().catch(undefined) }),
  component: Documents,
});

function Documents() {
  return <DocumentsPage teamKey={Route.useSearch().team} />;
}
