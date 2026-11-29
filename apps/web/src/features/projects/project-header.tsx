/** The top of a project's pages: where it is, and which of its pages this is. */
import { Link } from "@tanstack/react-router";
import { Box, Copy } from "lucide-react";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { TabBar } from "@/features/issues/tab-bar";
import { ViewToggle } from "@/features/issues/view-toggle";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";

export function ProjectHeader({
  projectId,
  page,
}: {
  projectId: string;
  page: "overview" | "issues";
}) {
  const { slug, lookups } = useWorkspace();
  const params = { slug, id: projectId };
  return (
    <>
      <PageHeader
        actions={
          <>
            <SiblingKeys kind="project" id={projectId} />
            <FavoriteButton
              kind="project"
              id={projectId}
              label={lookups.projects.get(projectId)?.name ?? "Project"}
            />
            {page === "issues" && <ViewToggle />}
          </>
        }
        crumbs={[
          <Link key="all" to="/$slug/projects" params={{ slug }}>
            Projects
          </Link>,
          lookups.projects.get(projectId)?.name ?? "Project",
        ]}
      />
      <TabBar
        tabs={[
          {
            label: "Overview",
            icon: <Box size={13} />,
            selected: page === "overview",
            link: { to: "/$slug/project/$id/overview", params },
          },
          {
            label: "Issues",
            icon: <Copy size={13} />,
            selected: page === "issues",
            link: { to: "/$slug/project/$id", params },
          },
        ]}
      />
    </>
  );
}
