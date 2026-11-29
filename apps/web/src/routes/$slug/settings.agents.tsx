import { createFileRoute } from "@tanstack/react-router";
import { AgentsPage } from "@/features/settings/agents/agents-page";

export const Route = createFileRoute("/$slug/settings/agents")({ component: AgentsPage });
