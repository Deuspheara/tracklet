import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { GithubPage } from "@/features/settings/integrations/github-page";

export const Route = createFileRoute("/$slug/settings/github")({
  // The connect flow comes back here saying how it went.
  validateSearch: z.object({
    connected: z.string().max(200).optional().catch(undefined),
    problem: z.string().max(300).optional().catch(undefined),
  }),
  component: SettingsGithub,
});

function SettingsGithub() {
  return <GithubPage returned={Route.useSearch()} />;
}
