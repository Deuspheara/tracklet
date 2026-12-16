import { createFileRoute, redirect } from "@tanstack/react-router";
import { z } from "zod";
import { journalShown } from "@/features/journal/flag";
import { JournalPage } from "@/features/journal/journal-page";

export const Route = createFileRoute("/$slug/journal")({
  validateSearch: z.object({
    who: z.enum(["all", "people", "agents"]).optional().catch(undefined),
    mine: z.boolean().optional().catch(undefined),
  }),
  beforeLoad: ({ params }) => {
    if (!journalShown())
      throw redirect({ to: "/$slug/my-issues", params, search: { tab: "activity" } });
  },
  component: Page,
});

function Page() {
  const { who = "all", mine = false } = Route.useSearch();
  return <JournalPage who={who} mine={mine} />;
}
