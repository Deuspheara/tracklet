/** The desktop's sidebar: your pages, the workspace's, favorites, views and teams. */

import {
  Bot,
  Box,
  FileEdit,
  FileText,
  Focus,
  Inbox,
  Layers,
  PanelLeftClose,
  Plus,
  Search,
  SquarePen,
  Target,
} from "lucide-react";
import type { ReactNode } from "react";
import { IconButton } from "@/components/tracklet/icon-button";
import { FavoriteLinks } from "@/features/favorites/favorite-links";
import { useWorkspace } from "@/features/workspace/context";
import { t } from "@/i18n";
import { MoreMenu } from "./more-menu";
import { useShell } from "./shell-state";
import { SidebarFooter } from "./sidebar-footer";
import { SidebarLink } from "./sidebar-link";
import { SidebarSection } from "./sidebar-section";
import { TeamLinks } from "./team-links";
import { useShellData } from "./use-shell-data";
import { ViewsSection } from "./views-section";
import { WorkspaceMenu } from "./workspace-menu";

export function Sidebar({
  online,
  railed = false,
  foot,
}: {
  online: boolean;
  railed?: boolean;
  foot?: ReactNode;
}) {
  const { slug, directory, me } = useWorkspace();
  const { createIssue, openPalette, toggleSidebar } = useShell();
  // Your own teams; someone who belongs to none still reaches every team they can read.
  const mine = directory.teams.filter((t) => t.member_ids.includes(me));
  const teams = mine.length > 0 ? mine : directory.teams;
  const params = { slug };
  const counts = useShellData().data;
  const everywhere = { includeSearch: true };

  return (
    <div className="flex h-full w-(--size-sidebar-w) shrink-0 flex-col bg-window pb-2">
      <div className="flex h-[54px] shrink-0 items-center justify-between gap-1 pr-3 pl-3">
        <WorkspaceMenu />
        {!railed && (
          <div className="flex shrink-0 items-center gap-0.5">
            <IconButton label={t("nav.searchKey")} onClick={openPalette}>
              <Search size={16} />
            </IconButton>
            <IconButton
              label={t("nav.newIssue")}
              className="bg-control"
              onClick={() => createIssue()}
            >
              <SquarePen size={15} />
            </IconButton>
            <IconButton label={t("sidebar.fold")} onClick={toggleSidebar}>
              <PanelLeftClose size={16} />
            </IconButton>
          </div>
        )}
      </div>
      <nav aria-label={t("nav.main")} className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <SidebarLink
          to="/$slug/inbox"
          params={params}
          icon={<Inbox size={16} />}
          label={t("nav.inbox")}
          badge={counts?.unread}
        />
        <SidebarLink
          to="/$slug/my-issues"
          params={params}
          icon={<Focus size={16} />}
          label={t("nav.myIssues")}
        />
        <SidebarLink
          to="/$slug/agent"
          params={params}
          icon={<Bot size={16} />}
          label={t("nav.agent")}
        />
        {!!counts?.drafts && (
          <SidebarLink
            to="/$slug/drafts"
            params={params}
            icon={<FileEdit size={16} />}
            label={t("nav.drafts")}
            badge={counts.drafts}
          />
        )}
        <SidebarSection id="Workspace" title={t("nav.workspace")}>
          <SidebarLink
            to="/$slug/initiatives"
            params={params}
            icon={<Target size={16} />}
            label={t("nav.initiatives")}
          />
          <SidebarLink
            to="/$slug/projects"
            params={params}
            icon={<Box size={16} />}
            label={t("nav.projects")}
            activeOptions={everywhere}
          />
          <SidebarLink
            to="/$slug/documents"
            params={params}
            icon={<FileText size={16} />}
            label={t("nav.documents")}
            activeOptions={everywhere}
          />
          <SidebarLink
            to="/$slug/views"
            params={params}
            icon={<Layers size={16} />}
            label={t("nav.views")}
            activeOptions={everywhere}
          />
          <MoreMenu />
        </SidebarSection>
        <FavoriteLinks />
        <ViewsSection />
        <SidebarSection id="Your teams" title={t("nav.yourTeams")}>
          {teams.map((team) => (
            <TeamLinks
              key={team.id}
              team={team}
              waiting={counts?.triage[team.id]}
              only={teams.length === 1}
            />
          ))}
        </SidebarSection>
        {/* Only admins may invite. */}
        {directory.me.role >= 2 && (
          <div className="mt-2.5 flex shrink-0 flex-col">
            <SidebarLink
              to="/$slug/settings/members"
              params={params}
              icon={<Plus size={16} />}
              label={t("nav.invite")}
              activeOptions={everywhere}
              search={{ invite: true }}
            />
          </div>
        )}
      </nav>
      {foot}
      <SidebarFooter online={online} help={!railed} />
    </div>
  );
}
