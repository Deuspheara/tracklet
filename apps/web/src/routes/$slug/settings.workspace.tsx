import { createFileRoute } from "@tanstack/react-router";
import { WorkspacePage } from "@/features/settings/workspace-page";

export const Route = createFileRoute("/$slug/settings/workspace")({ component: WorkspacePage });
