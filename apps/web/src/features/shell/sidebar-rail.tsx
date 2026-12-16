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
import { t } from "@/i18n";
import { useShell } from "./shell-state";
import { useShellData } from "./use-shell-data";

const SPOT =
  "relative flex size-11 shrink-0 items-center justify-center rounded-(--radius-item) text-fg-tertiary hover:bg-row-hover hover:text-fg";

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
        aria-label={t("sidebar.open")}
        title={t("sidebar.openShortcut")}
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
        aria-label={t("nav.search")}
        title={t("nav.searchShortcut")}
        className={SPOT}
      >
        <Search size={18} />
      </Link>
      <button
        type="button"
        aria-label={t("nav.newIssue")}
        title={t("nav.newIssue")}
        className={SPOT}
        onClick={() => createIssue()}
      >
        <SquarePen size={18} />
      </button>
      <Divider />
      <nav
        aria-label={t("nav.main")}
        className="flex min-h-0 flex-1 flex-col items-center gap-1 overflow-y-auto"
      >
        <RailLink to="/$slug/inbox" params={params} label={t("nav.inbox")} badge={counts?.unread}>
          <Inbox size={18} />
        </RailLink>
        <RailLink to="/$slug/my-issues" params={params} label={t("nav.myIssues")}>
          <Focus size={18} />
        </RailLink>
        <RailLink to="/$slug/agent" params={params} label={t("nav.agent")}>
          <Bot size={18} />
        </RailLink>
        {!!counts?.drafts && (
          <RailLink
            to="/$slug/drafts"
            params={params}
            label={t("nav.drafts")}
            badge={counts.drafts}
          >
            <FileEdit size={18} />
          </RailLink>
        )}
        <Divider />
        <RailLink to="/$slug/initiatives" params={params} label={t("nav.initiatives")}>
          <Target size={18} />
        </RailLink>
        <RailLink to="/$slug/projects" params={params} label={t("nav.projects")}>
          <Box size={18} />
        </RailLink>
        <RailLink to="/$slug/documents" params={params} label={t("nav.documents")}>
          <FileText size={18} />
        </RailLink>
        <RailLink to="/$slug/views" params={params} label={t("nav.views")}>
          <Layers size={18} />
        </RailLink>
        <Divider />
        {teams.map((team) => (
          <RailLink
            key={team.id}
            to="/$slug/team/$key"
            params={{ slug, key: team.key }}
            label={t("nav.teamIssues", { team: team.name })}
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
