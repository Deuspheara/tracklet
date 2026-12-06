/**
 * The sidebar folded to a 64px column of icons, for tablets: the page keeps the room and every
 * destination stays one tap away. The menu button opens the full sidebar.
 */
import { Link, type LinkProps } from "@tanstack/react-router";
import {
  Bot,
  Box,
  FileEdit,
  FileText,
  Focus,
  Inbox,
  Layers,
  Menu,
  Search,
  SquarePen,
  Target,
} from "lucide-react";
import type { ReactNode } from "react";
import { TeamMark, WorkspaceMark } from "@/components/tracklet/logo";
import { useWorkspace } from "@/features/workspace/context";
import { teamColor } from "@/features/workspace/lookups";
import { useShell } from "./shell-state";
import { useShellData } from "./use-shell-data";

const SPOT =
  "relative flex size-11 shrink-0 items-center justify-center rounded-lg text-fg-tertiary hover:bg-row-hover hover:text-fg";

export function SidebarRail() {
  const { slug, directory, me } = useWorkspace();
  const { createIssue, toggleSidebar } = useShell();
  const mine = directory.teams.filter((t) => t.member_ids.includes(me));
  const teams = mine.length > 0 ? mine : directory.teams;
  const counts = useShellData().data;
  const params = { slug };
  return (
    <div className="flex h-full w-16 shrink-0 flex-col items-center gap-1 bg-window py-2">
      <button
        type="button"
        aria-label="Open sidebar"
        title="Sidebar ([)"
        className={SPOT}
        onClick={toggleSidebar}
      >
        <Menu size={18} />
      </button>
      <span className="flex size-11 items-center justify-center" aria-hidden>
        <WorkspaceMark />
      </span>
      <Link
        to="/$slug/search"
        params={params}
        aria-label="Search"
        title="Search (/)"
        className={SPOT}
      >
        <Search size={18} />
      </Link>
      <button
        type="button"
        aria-label="New issue (C)"
        title="New issue (C)"
        className={SPOT}
        onClick={() => createIssue()}
      >
        <SquarePen size={18} />
      </button>
      <Divider />
      <nav
        aria-label="Main"
        className="flex min-h-0 flex-1 flex-col items-center gap-1 overflow-y-auto"
      >
        <RailLink to="/$slug/inbox" params={params} label="Inbox" badge={counts?.unread}>
          <Inbox size={18} />
        </RailLink>
        <RailLink to="/$slug/my-issues" params={params} label="My issues">
          <Focus size={18} />
        </RailLink>
        <RailLink to="/$slug/agent" params={params} label="Agent">
          <Bot size={18} />
        </RailLink>
        {!!counts?.drafts && (
          <RailLink to="/$slug/drafts" params={params} label="Drafts" badge={counts.drafts}>
            <FileEdit size={18} />
          </RailLink>
        )}
        <Divider />
        <RailLink to="/$slug/initiatives" params={params} label="Initiatives">
          <Target size={18} />
        </RailLink>
        <RailLink to="/$slug/projects" params={params} label="Projects">
          <Box size={18} />
        </RailLink>
        <RailLink to="/$slug/documents" params={params} label="Documents">
          <FileText size={18} />
        </RailLink>
        <RailLink to="/$slug/views" params={params} label="Views">
          <Layers size={18} />
        </RailLink>
        <Divider />
        {teams.map((team) => (
          <RailLink
            key={team.id}
            to="/$slug/team/$key"
            params={{ slug, key: team.key }}
            label={`${team.name} issues`}
          >
            <TeamMark name={team.name} color={teamColor(team)} size={18} />
          </RailLink>
        ))}
      </nav>
    </div>
  );
}

function RailLink({
  label,
  badge,
  children,
  ...link
}: LinkProps & { label: string; badge?: number; children: ReactNode }) {
  return (
    <Link
      {...link}
      aria-label={label}
      title={label}
      activeOptions={{ includeSearch: false }}
      className={`${SPOT} data-[status=active]:bg-sidebar-active data-[status=active]:text-fg`}
    >
      {children}
      {badge ? (
        <span className="absolute top-1 right-1 flex h-4 min-w-4 items-center justify-center rounded-full bg-brand px-1 text-[10px] font-medium text-brand-fg">
          {badge}
        </span>
      ) : null}
    </Link>
  );
}

const Divider = () => <span aria-hidden className="my-1 h-px w-6 shrink-0 bg-panel" />;
