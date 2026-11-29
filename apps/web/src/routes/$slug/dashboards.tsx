import { createFileRoute } from "@tanstack/react-router";
import { DashboardsPage } from "@/features/dashboards/dashboards-page";

export const Route = createFileRoute("/$slug/dashboards")({ component: DashboardsPage });
