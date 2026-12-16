import { createFileRoute, redirect } from "@tanstack/react-router";
import { reviewShown } from "@/features/review/flag";
import { TriagePage } from "@/features/triage/triage-page";

export const Route = createFileRoute("/$slug/team/$key_/triage")({
  // The old address of a team's queue: it lives on as that team's filter of the one queue.
  beforeLoad: ({ params: { slug, key } }) => {
    if (reviewShown())
      throw redirect({ to: "/$slug/review", params: { slug }, search: { team: key } });
  },
  component: Page,
});

function Page() {
  return <TriagePage teamKey={Route.useParams().key} />;
}
