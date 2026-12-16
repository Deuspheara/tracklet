import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { AutomationsPage } from "@/features/automations/automations-page";

export const Route = createFileRoute("/$slug/settings/automations")({
  validateSearch: z.object({ team: z.string().optional().catch(undefined) }),
  component: Automations,
});

function Automations() {
  return <AutomationsPage teamKey={Route.useSearch().team} />;
}
