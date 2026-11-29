import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { arrangement } from "@/features/projects/arrange";
import { ProjectsPage } from "@/features/projects/projects-page";

export const Route = createFileRoute("/$slug/projects")({
  validateSearch: arrangement.extend({
    team: z.string().optional().catch(undefined),
    view: z.enum(["timeline"]).optional().catch(undefined),
  }),
  component: Projects,
});

function Projects() {
  const { team, view, ...arrange } = Route.useSearch();
  return <ProjectsPage teamKey={team} timeline={view === "timeline"} arrange={arrange} />;
}
