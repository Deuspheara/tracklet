import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { InboxPage } from "@/features/inbox/inbox-page";

export const Route = createFileRoute("/$slug/inbox")({
  validateSearch: z.object({ item: z.guid().optional().catch(undefined) }),
  component: Inbox,
});

function Inbox() {
  return <InboxPage selected={Route.useSearch().item} />;
}
