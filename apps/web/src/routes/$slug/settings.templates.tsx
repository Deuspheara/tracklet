import { createFileRoute } from "@tanstack/react-router";
import { TemplatesPage } from "@/features/settings/templates-page";

export const Route = createFileRoute("/$slug/settings/templates")({ component: TemplatesPage });
