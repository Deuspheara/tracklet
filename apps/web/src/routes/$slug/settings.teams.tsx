import { createFileRoute } from "@tanstack/react-router";
import { TeamsPage } from "@/features/settings/teams/teams-page";

export const Route = createFileRoute("/$slug/settings/teams")({ component: TeamsPage });
