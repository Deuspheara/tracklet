/** The top of a project's pages: where it is, and which of its pages this is. */

import { Link } from "@tanstack/react-router";
import { Box, Copy } from "lucide-react";
import { ProjectIcon } from "@/features/avatars/icons";
import { SiblingKeys } from "@/features/commands/sibling-keys";
import { FavoriteButton } from "@/features/favorites/favorite-button";
import { type Tab, TabBar } from "@/features/issues/tab-bar";
import { PageHeader } from "@/features/shell/page-header";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";

export function useProjectTabs(projectId: string, page: "overview" | "issues"): Tab[] {
  const { slug } = useWorkspace();
  const params = { slug, id: projectId };
  return [
    {
      label: t("projects.overview"),
      icon: <Box size={13} />,
      selected: page === "overview",
      link: { to: "/$slug/project/$id/overview", params },
    },
    {
      label: t("projects.issues"),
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
              label={lookups.projects.get(projectId)?.name ?? t("projects.project")}
            />
          </>
        }
        crumbs={[
          <Link key="all" to="/$slug/projects" params={{ slug }}>
            {t("projects.title")}
          </Link>,
          <span key="name" className="flex items-center gap-2">
            <ProjectIcon project={lookups.projects.get(projectId)} size={18} />
            {lookups.projects.get(projectId)?.name ?? t("projects.project")}
          </span>,
        ]}
        title={lookups.projects.get(projectId)?.name ?? t("projects.project")}
      />
      {/* The list of issues puts these in its own bar. */}
      {page === "overview" && <TabBar tabs={tabs} />}
    </>
  );
}
