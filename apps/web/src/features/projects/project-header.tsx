/** The top of a project's pages: where it is, and which of its pages this is. */
import { Link } from "@tanstack/react-router";
import { Box, Copy } from "lucide-react";
import { ProjectIcon } from "@/features/avatars/icons";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { type Tab, TabBar } from "@/features/issues/tab-bar";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";

export function useProjectTabs(projectId: string, page: "overview" | "issues"): Tab[] {
  const { slug } = useWorkspace();
  const params = { slug, id: projectId };
  return [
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
  ];
}

export function ProjectHeader({
  projectId,
  page,
}: {
  projectId: string;
  page: "overview" | "issues";
}) {
  const { slug, lookups } = useWorkspace();
  const tabs = useProjectTabs(projectId, page);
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
          </>
        }
        crumbs={[
          <Link key="all" to="/$slug/projects" params={{ slug }}>
            Projects
          </Link>,
          <span key="name" className="flex items-center gap-2">
            <ProjectIcon project={lookups.projects.get(projectId)} size={18} />
            {lookups.projects.get(projectId)?.name ?? "Project"}
          </span>,
        ]}
        title={lookups.projects.get(projectId)?.name ?? "Project"}
      />
      {/* The list of issues puts these in its own bar. */}
      {page === "overview" && <TabBar tabs={tabs} />}
    </>
  );
}
