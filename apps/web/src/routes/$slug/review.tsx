import { createFileRoute, redirect, useNavigate } from "@tanstack/react-router";
import { z } from "zod";
import { reviewShown } from "@/features/review/flag";
import { ReviewPage } from "@/features/review/review-page";

export const Route = createFileRoute("/$slug/review")({
  validateSearch: z.object({ team: z.string().optional().catch(undefined) }),
  beforeLoad: ({ params }) => {
    if (!reviewShown()) throw redirect({ to: "/$slug/my-issues", params });
  },
  component: Page,
});

function Page() {
  const { slug } = Route.useParams();
  const { team } = Route.useSearch();
  const navigate = useNavigate();
  return (
    <ReviewPage
      teamKey={team}
      onTeam={(next) =>
        void navigate({
          to: "/$slug/review",
          params: { slug },
          search: { team: next },
          replace: true,
        })
      }
    />
  );
}
