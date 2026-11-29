import { createFileRoute } from "@tanstack/react-router";
import { TeamSettingsPage } from "@/features/settings/teams/team-page";

export const Route = createFileRoute("/$slug/settings/teams_/$key")({ component: TeamSettings });

function TeamSettings() {
  return <TeamSettingsPage teamKey={Route.useParams().key} />;
}
