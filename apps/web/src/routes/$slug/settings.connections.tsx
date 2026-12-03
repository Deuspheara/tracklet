import { createFileRoute } from "@tanstack/react-router";
import { ConnectionsPage } from "@/features/settings/integrations/connections-page";

export const Route = createFileRoute("/$slug/settings/connections")({
  component: ConnectionsPage,
});
