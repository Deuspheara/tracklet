import { createFileRoute } from "@tanstack/react-router";
import { getIssueOptions } from "@/api/generated/@tanstack/react-query.gen";
import { IssuePage } from "@/features/issue-detail/issue-page";

export const Route = createFileRoute("/$slug/issue/$identifier")({
  // The list stays up until the issue is there, so no skeleton flashes in between. A slow
  // answer (or none, offline) gives up waiting and the page shows its own loading state.
  loader: async ({ context, params }) => {
    const query = getIssueOptions({
      path: { ws: context.workspace.id, issue: params.identifier },
    });
    await Promise.race([
      context.queryClient.ensureQueryData(query).catch(() => {}),
      new Promise((done) => setTimeout(done, 600)),
    ]);
  },
  component: Issue,
});

function Issue() {
  return <IssuePage identifier={Route.useParams().identifier} />;
}
