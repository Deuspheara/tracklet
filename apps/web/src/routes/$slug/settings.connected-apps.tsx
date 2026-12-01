import { createFileRoute } from "@tanstack/react-router";
import { ConnectedAppsPage } from "@/features/settings/connected-apps/connected-apps-page";

export const Route = createFileRoute("/$slug/settings/connected-apps")({
  component: ConnectedAppsPage,
});
