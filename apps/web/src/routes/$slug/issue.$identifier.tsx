import { createFileRoute } from "@tanstack/react-router";
import { IssuePage } from "@/features/issue-detail/issue-page";

export const Route = createFileRoute("/$slug/issue/$identifier")({ component: Issue });

function Issue() {
  return <IssuePage identifier={Route.useParams().identifier} />;
}
