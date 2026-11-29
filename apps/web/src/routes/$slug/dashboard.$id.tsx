import { createFileRoute } from "@tanstack/react-router";
import { DashboardPage } from "@/features/dashboards/dashboard-page";

export const Route = createFileRoute("/$slug/dashboard/$id")({ component: Dashboard });

function Dashboard() {
  const { id } = Route.useParams();
  // Another dashboard is another page: its name field starts afresh.
  return <DashboardPage key={id} id={id} />;
}
