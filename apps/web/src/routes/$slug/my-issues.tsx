import { createFileRoute } from "@tanstack/react-router";
import { listSearch } from "@/features/issues/filters";
import { MyIssuesPage } from "@/features/issues/my-issues-page";
import { SplitView } from "@/features/issues/split-view";

export const Route = createFileRoute("/$slug/my-issues")({
  validateSearch: listSearch.extend(MyIssuesPage.search),
  component: MyIssues,
});

function MyIssues() {
  const tab = Route.useSearch().tab ?? "assigned";
  const page = <MyIssuesPage.Component tab={tab} />;
  // The activity tab lists events, not issues to open beside it.
  return tab === "activity" ? page : <SplitView>{page}</SplitView>;
}
