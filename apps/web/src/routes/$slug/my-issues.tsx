import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { MyIssuesPage } from "@/features/issues/my-issues-page";

export const Route = createFileRoute("/$slug/my-issues")({
  validateSearch: listSearch.extend(MyIssuesPage.search),
  component: MyIssues,
});

function MyIssues() {
  return <MyIssuesPage.Component tab={Route.useSearch().tab ?? "assigned"} />;
}
