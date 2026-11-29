import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { MembersPage } from "@/features/settings/members/members-page";

export const Route = createFileRoute("/$slug/settings/members")({
  validateSearch: z.object({ invite: z.boolean().optional().catch(undefined) }),
  component: MembersPage,
});
