import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { AgentPage } from "@/features/agent/agent-page";

export const Route = createFileRoute("/$slug/agent")({
  validateSearch: z.object({ chat: z.uuid().optional().catch(undefined) }),
  component: Agent,
});

function Agent() {
  return <AgentPage chat={Route.useSearch().chat} />;
}
