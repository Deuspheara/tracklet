/**
 * The rail: a column of icons, always at the left on a desktop and a tablet, beside the sidebar.
 * The top holds the big zones, each with its count; the foot holds what must be seen everywhere:
 * the month's credits, help, settings and the workspace. A tablet folds the sidebar into it.
 */

import { Link, type LinkProps } from "@tanstack/react-router";
import {
  Bell,
  Bot,
  Box,
  CircleHelp,
  FileEdit,
  FileText,
  Focus,
  Layers,
  PanelLeftClose,
  PanelLeftOpen,
  Search,
  Settings,
  SquarePen,
  Target,
} from "lucide-react";
import type { ReactNode } from "react";
import { TeamMark } from "@/components/tracklet/logo";
import { useWorkspace } from "@/features/workspace/context";
import { teamColor } from "@/features/workspace/lookups";
import { t } from "@/i18n";
import { SPOT, Tip } from "./rail-tip";
import { useShell } from "./shell-state";
import { UsageRing } from "./usage-ring";
import { useShellData } from "./use-shell-data";
import { WorkspaceMenu } from "./workspace-menu";

export function SidebarRail() {
  const { slug, directory, me } = useWorkspace();
  const { createIssue, toggleSidebar, openPalette, openHelp, sidebarOpen } = useShell();
  const mine = directory.teams.filter((t) => t.member_ids.includes(me));
  const teams = mine.length > 0 ? mine : directory.teams;
  const counts = useShellData().data;
  const params = { slug };
  const Panel = sidebarOpen ? PanelLeftClose : PanelLeftOpen;
  const panel = sidebarOpen ? t("sidebar.fold") : t("sidebar.open");
  return (
    <div className="flex h-full w-14 shrink-0 flex-col items-center gap-1 bg-window py-2 in-data-[form=tablet]:w-16">
      <Tip label={panel} keys="[">
        <button type="button" aria-label={panel} className={SPOT} onClick={toggleSidebar}>
          <Panel size={18} />
        </button>
      </Tip>
      <Tip label={t("nav.search")} keys="⌘K">
        <button type="button" aria-label={t("nav.search")} className={SPOT} onClick={openPalette}>
          <Search size={18} />
        </button>
      </Tip>
      <Tip label={t("nav.newIssueLabel")} keys="C">
        <button
          type="button"
          aria-label={t("nav.newIssue")}
          className={SPOT}
          onClick={() => createIssue()}
        >
          <SquarePen size={18} />
        </button>
      </Tip>
      <Divider />
      <nav
        aria-label={t("rail.zones")}
        className="flex min-h-0 flex-1 flex-col items-center gap-1 overflow-y-auto"
      >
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
        {!sidebarOpen &&
          teams.map((team) => (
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
      <UsageRing />
      <RailLink to="/$slug/inbox" params={params} label={t("nav.inbox")} badge={counts?.unread}>
        <Bell size={18} />
      </RailLink>
      <Tip label={t("nav.shortcuts")} keys="?">
        <button
          type="button"
          aria-label={t("nav.shortcutsKey")}
          className={SPOT}
          onClick={openHelp}
        >
          <CircleHelp size={18} />
        </button>
      </Tip>
      <Tip label={t("nav.settings")}>
        <Link
          to="/$slug/settings/preferences"
          params={params}
          aria-label={t("nav.settings")}
          className={SPOT}
        >
          <Settings size={18} />
        </Link>
      </Tip>
      <WorkspaceMenu compact />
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
    <Tip label={label}>
      <Link
        {...link}
        aria-label={label}
        activeOptions={{ includeSearch: false }}
        className={`${SPOT} data-[status=active]:bg-sidebar-active data-[status=active]:text-fg data-[status=active]:after:absolute data-[status=active]:after:bottom-0.5 data-[status=active]:after:h-0.5 data-[status=active]:after:w-4 data-[status=active]:after:rounded-full data-[status=active]:after:bg-brand`}
      >
        {children}
        {badge ? (
          <span className="absolute top-0.5 right-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-brand px-1 text-[10px] font-medium text-brand-fg">
            {badge}
          </span>
        ) : null}
      </Link>
    </Tip>
  );
}

const Divider = () => <span aria-hidden className="my-1 h-px w-6 shrink-0 bg-panel" />;
