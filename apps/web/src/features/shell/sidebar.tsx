/** The desktop's sidebar: your pages, the workspace's, favorites, views and teams. */
import { Link } from "@tanstack/react-router";
import {
  Bot,
  Box,
  FileEdit,
  FileText,
  Focus,
  Inbox,
  Layers,
  Plus,
  Search,
  SquarePen,
  Target,
} from "lucide-react";
import { IconButton } from "@/components/tracklet/icon-button";
import { FavoriteLinks } from "@/features/favorites/favorite-links";
import { useWorkspace } from "@/features/workspace/context";
import { MoreMenu } from "./more-menu";
import { useShell } from "./shell-state";
import { SidebarFooter } from "./sidebar-footer";
import { SidebarLink } from "./sidebar-link";
import { SidebarSection } from "./sidebar-section";
import { TeamLinks } from "./team-links";
import { useShellData } from "./use-shell-data";
import { ViewsSection } from "./views-section";
import { WorkspaceMenu } from "./workspace-menu";

export function Sidebar({ online }: { online: boolean }) {
  const { slug, directory, me } = useWorkspace();
  const { createIssue } = useShell();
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
        <div className="flex shrink-0 items-center gap-0.5">
          <Link
            to="/$slug/search"
            params={params}
            aria-label="Search"
            title="Search (/)"
            className="flex size-7 items-center justify-center rounded-md text-fg-tertiary hover:bg-popover-hover hover:text-fg"
          >
            <Search size={16} />
          </Link>
          <IconButton label="New issue (C)" className="bg-control" onClick={() => createIssue()}>
            <SquarePen size={15} />
          </IconButton>
        </div>
      </div>
      <nav aria-label="Main" className="flex min-h-0 flex-1 flex-col overflow-y-auto">
        <SidebarLink
          to="/$slug/inbox"
          params={params}
          icon={<Inbox size={16} />}
          label="Inbox"
          badge={counts?.unread}
        />
        <SidebarLink
          to="/$slug/my-issues"
          params={params}
          icon={<Focus size={16} />}
          label="My issues"
        />
        <SidebarLink to="/$slug/agent" params={params} icon={<Bot size={16} />} label="Agent" />
        {!!counts?.drafts && (
          <SidebarLink
            to="/$slug/drafts"
            params={params}
            icon={<FileEdit size={16} />}
            label="Drafts"
            badge={counts.drafts}
          />
        )}
        <SidebarSection title="Workspace">
          <SidebarLink
            to="/$slug/initiatives"
            params={params}
            icon={<Target size={16} />}
            label="Initiatives"
          />
          <SidebarLink
            to="/$slug/projects"
            params={params}
            icon={<Box size={16} />}
            label="Projects"
            activeOptions={everywhere}
          />
          <SidebarLink
            to="/$slug/documents"
            params={params}
            icon={<FileText size={16} />}
            label="Documents"
            activeOptions={everywhere}
          />
          <SidebarLink
            to="/$slug/views"
            params={params}
            icon={<Layers size={16} />}
            label="Views"
            activeOptions={everywhere}
          />
          <MoreMenu />
        </SidebarSection>
        <FavoriteLinks />
        <ViewsSection />
        <SidebarSection title="Your teams">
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
              label="Invite people"
              activeOptions={everywhere}
              search={{ invite: true }}
            />
          </div>
        )}
      </nav>
      <SidebarFooter online={online} />
    </div>
  );
}
