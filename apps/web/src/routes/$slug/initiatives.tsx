import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { InitiativesPage } from "@/features/initiatives/initiatives-page";

export const Route = createFileRoute("/$slug/initiatives")({
  validateSearch: z.object({ new: z.boolean().optional().catch(undefined) }),
  component: InitiativesPage,
});
