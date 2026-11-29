import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { ViewsPage } from "@/features/views/views-page";

export const Route = createFileRoute("/$slug/views")({
  validateSearch: z.object({ team: z.string().optional().catch(undefined) }),
  component: Views,
});

function Views() {
  return <ViewsPage teamKey={Route.useSearch().team} />;
}
