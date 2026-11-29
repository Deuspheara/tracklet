import { createFileRoute } from "@tanstack/react-router";
import { LabelsPage } from "@/features/settings/labels-page";

export const Route = createFileRoute("/$slug/settings/labels")({ component: LabelsPage });
