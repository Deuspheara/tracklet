import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { listSearch } from "@/features/issues/filters";
import { SplitView } from "@/features/issues/split-view";
import { TeamPage } from "@/features/issues/team-page";

export const Route = createFileRoute("/$slug/team/$key")({
  validateSearch: listSearch.extend({
    scope: z.enum(["all", "active", "backlog"]).optional().catch(undefined),
  }),
  component: Team,
});

function Team() {
  const { key } = Route.useParams();
  const { scope = "all" } = Route.useSearch();
  return (
    <SplitView>
      <TeamPage teamKey={key} scope={scope} />
    </SplitView>
  );
}
