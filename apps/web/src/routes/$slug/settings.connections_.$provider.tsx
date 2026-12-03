import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { ConnectionPage } from "@/features/settings/integrations/connection-page";

export const Route = createFileRoute("/$slug/settings/connections_/$provider")({
  // The connect flow comes back here saying how it went.
  validateSearch: z.object({
    connected: z.string().max(200).optional().catch(undefined),
    problem: z.string().max(300).optional().catch(undefined),
  }),
  component: SettingsConnection,
});

function SettingsConnection() {
  const { provider } = Route.useParams();
  return <ConnectionPage provider={provider} returned={Route.useSearch()} />;
}
